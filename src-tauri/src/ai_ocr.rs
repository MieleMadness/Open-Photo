//! English-first local OCR using pinned PP-OCR mobile detector + recognizer models.
//! OCR text is stored in local application data; original media remains read-only.
use crate::ai_runtime::WorkCheckpoint;
use image::{imageops::FilterType, GenericImageView, RgbImage};
use ort::session::Session;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{collections::VecDeque, path::Path, time::UNIX_EPOCH};

const DETECTOR_SIZE: usize = 640;
const DETECTOR_THRESHOLD: f32 = 0.30;
const MIN_COMPONENT_PIXELS: usize = 18;
const MAX_REGIONS: usize = 64;
const RECOGNIZER_HEIGHT: usize = 48;
const RECOGNIZER_WIDTH: usize = 320;
const RECOGNIZER_WIDTH_BUCKETS: [usize; 4] = [RECOGNIZER_WIDTH, 480, 640, 960];
const MAX_BATCH: usize = 256;
// The pinned model has a space in its embedded dictionary and a second
// space class appended by RapidOCR, in addition to the leading CTC blank.
const OCR_CHARS: &str =
    "0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_\u{60}abcdefghijklmnopqrstuvwxyz{|}~!\"#$%&'()*+,-./  ";

#[derive(Clone, Serialize)]
pub struct OcrRegion {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    text: String,
    confidence: f32,
}

#[derive(Serialize)]
pub struct OcrPhotoResult {
    root: String,
    path: String,
    text: String,
    regions: Vec<OcrRegion>,
}

#[derive(Serialize)]
pub struct OcrBatchResult {
    requested: usize,
    cancelled: usize,
    indexed: usize,
    skipped: usize,
    failed: usize,
    regions: usize,
    errors: Vec<String>,
}

#[derive(Serialize)]
pub struct OcrSearchMatch {
    root: String,
    path: String,
    text: String,
}

pub(crate) fn database() -> Result<Connection, String> {
    let directory = dirs::data_local_dir()
        .ok_or("Windows local data directory unavailable")?
        .join("Open-Photo");
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let connection =
        Connection::open(directory.join("ai-ocr.sqlite")).map_err(|e| e.to_string())?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS ocr_index (
                root TEXT NOT NULL,
                path TEXT NOT NULL,
                modified_unix INTEGER NOT NULL,
                detector_key TEXT NOT NULL,
                recognizer_key TEXT NOT NULL,
                text TEXT NOT NULL,
                regions_json TEXT NOT NULL,
                PRIMARY KEY(root,path)
            );
            CREATE INDEX IF NOT EXISTS idx_ocr_models
              ON ocr_index(detector_key,recognizer_key);",
        )
        .map_err(|e| e.to_string())?;
    crate::source_version::initialize(&connection)?;
    Ok(connection)
}

fn modified_unix(path: &Path) -> Result<i64, String> {
    path.metadata()
        .map_err(|e| e.to_string())?
        .modified()
        .map_err(|e| e.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())
        .map(|duration| duration.as_secs() as i64)
}

fn sessions(device: Option<&str>) -> Result<(Session, Session, String, String), String> {
    sessions_checked(device, |_| Ok(()))
}
fn sessions_checked(
    device: Option<&str>,
    mut check: impl FnMut(WorkCheckpoint) -> Result<(), String>,
) -> Result<(Session, Session, String, String), String> {
    crate::ai_runtime::normalized_device(device)?;
    check(WorkCheckpoint::ModelVerification)?;
    let (detector_key, recognizer_key) = crate::ai_models::validate_supported_ocr_bundle()?;
    check(WorkCheckpoint::Runtime)?;
    let environment = crate::ai_runtime::environment()?;

    check(WorkCheckpoint::Detector)?;
    let detector_path = crate::ai_models::installed_model_path("ocr")?;
    let detector = crate::ai_runtime::load_session(
        &environment,
        device,
        &detector_path,
        "PP-OCR detector",
        || check(WorkCheckpoint::Detector),
    )?;
    if detector.inputs().len() != 1 || detector.outputs().len() != 1 {
        return Err("Supported OCR detector must expose one input and one output".into());
    }

    check(WorkCheckpoint::Secondary)?;
    let recognizer_path = crate::ai_models::installed_model_path("ocr_recognizer")?;
    let recognizer = crate::ai_runtime::load_session(
        &environment,
        device,
        &recognizer_path,
        "PP-OCR recognizer",
        || check(WorkCheckpoint::Secondary),
    )?;
    if recognizer.inputs().len() != 1 || recognizer.outputs().len() != 1 {
        return Err("Supported OCR recognizer must expose one input and one output".into());
    }

    check(WorkCheckpoint::Ready)?;
    Ok((detector, recognizer, detector_key, recognizer_key))
}

fn detector_tensor(image: &image::DynamicImage) -> Result<Vec<f32>, String> {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Err("Cannot OCR an empty image".into());
    }
    let rgb = image
        .resize_exact(
            DETECTOR_SIZE as u32,
            DETECTOR_SIZE as u32,
            FilterType::Triangle,
        )
        .to_rgb8();
    let mean = [0.485_f32, 0.456, 0.406];
    let std = [0.229_f32, 0.224, 0.225];
    let plane = DETECTOR_SIZE * DETECTOR_SIZE;
    let mut values = vec![0.0_f32; plane * 3];
    for y in 0..DETECTOR_SIZE {
        for x in 0..DETECTOR_SIZE {
            let pixel = rgb.get_pixel(x as u32, y as u32);
            let index = y * DETECTOR_SIZE + x;
            for channel in 0..3 {
                values[index + plane * channel] =
                    (f32::from(pixel[channel]) / 255.0 - mean[channel]) / std[channel];
            }
        }
    }
    Ok(values)
}

#[derive(Clone, Copy)]
struct HeatBox {
    x1: usize,
    y1: usize,
    x2: usize,
    y2: usize,
    pixels: usize,
}

fn recognition_crop(
    region: &HeatBox,
    neighbors: &[HeatBox],
    (map_width, map_height): (usize, usize),
    (source_width, source_height): (u32, u32),
) -> (u32, u32, u32, u32) {
    let scale_x = source_width as f32 / map_width as f32;
    let scale_y = source_height as f32 / map_height as f32;
    let height = (region.y2 - region.y1 + 1) as f32;
    let padding_x = ((region.x2 - region.x1 + 1) as f32 * 0.08).max(2.0);
    let padding_y = (height * 0.18).max(2.0);
    let left = (region.x1 as f32 - padding_x).max(0.0) * scale_x;
    let right = (region.x2 as f32 + 1.0 + padding_x).min(map_width as f32) * scale_x;
    let core_top = region.y1 as f32;
    let core_bottom = (region.y2 + 1) as f32;
    let mut top = (core_top - padding_y).max(0.0);
    let mut bottom = (core_bottom + padding_y).min(map_height as f32);
    // Wide, thin heat-map components can clip glyphs and force horizontal
    // compression. Preserve more of their vertical context without crossing
    // the midpoint to another component on the same text column.
    if (right - left) * RECOGNIZER_HEIGHT as f32
        > (bottom - top) * scale_y * RECOGNIZER_WIDTH as f32
    {
        let vertical_padding = (height * 0.8).max(padding_y);
        let mut extended_top = (core_top - vertical_padding).max(0.0);
        let mut extended_bottom = (core_bottom + vertical_padding).min(map_height as f32);
        for other in neighbors {
            if other.x1 > region.x2 || other.x2 < region.x1 {
                continue;
            }
            if other.y2 < region.y1 {
                extended_top = extended_top.max((core_top + (other.y2 + 1) as f32) / 2.0);
            } else if other.y1 > region.y2 {
                extended_bottom = extended_bottom.min((core_bottom + other.y1 as f32) / 2.0);
            }
        }
        top = top.min(extended_top);
        bottom = bottom.max(extended_bottom);
    }
    let x1 = left as u32;
    let y1 = (top * scale_y) as u32;
    let x2 = right.ceil() as u32;
    let y2 = (bottom * scale_y).ceil() as u32;
    (
        x1.min(source_width.saturating_sub(1)),
        y1.min(source_height.saturating_sub(1)),
        x2.min(source_width).max(x1 + 1),
        y2.min(source_height).max(y1 + 1),
    )
}

fn detect_regions(
    session: &mut Session,
    image: &image::DynamicImage,
) -> Result<Vec<(u32, u32, u32, u32)>, String> {
    let values = detector_tensor(image)?;
    let tensor = ort::value::Tensor::from_array((
        [1usize, 3, DETECTOR_SIZE, DETECTOR_SIZE],
        values.into_boxed_slice(),
    ))
    .map_err(|e| e.to_string())?;
    let outputs = session
        .run(ort::inputs![tensor])
        .map_err(|e| format!("OCR detection failed: {e}"))?;
    if outputs.len() != 1 {
        return Err("OCR detector returned an unexpected output count".into());
    }
    let (shape, data) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("OCR detector output is not float32: {e}"))?;
    let dims: Vec<usize> = shape.iter().map(|value| *value as usize).collect();
    if dims.len() < 2 {
        return Err("OCR detector output shape is invalid".into());
    }
    let map_height = *dims.get(dims.len() - 2).ok_or("Missing OCR map height")?;
    let map_width = *dims.last().ok_or("Missing OCR map width")?;
    if map_width == 0 || map_height == 0 || data.len() < map_width * map_height {
        return Err("OCR detector output map is empty".into());
    }

    let map = &data[data.len() - map_width * map_height..];
    let mut visited = vec![false; map_width * map_height];
    let mut boxes = Vec::new();
    for y in 0..map_height {
        for x in 0..map_width {
            let start = y * map_width + x;
            if visited[start] || map[start] < DETECTOR_THRESHOLD {
                continue;
            }
            visited[start] = true;
            let mut queue = VecDeque::from([(x, y)]);
            let mut component = HeatBox {
                x1: x,
                y1: y,
                x2: x,
                y2: y,
                pixels: 0,
            };
            while let Some((cx, cy)) = queue.pop_front() {
                component.x1 = component.x1.min(cx);
                component.y1 = component.y1.min(cy);
                component.x2 = component.x2.max(cx);
                component.y2 = component.y2.max(cy);
                component.pixels += 1;
                for (nx, ny) in [
                    (cx.wrapping_sub(1), cy),
                    (cx + 1, cy),
                    (cx, cy.wrapping_sub(1)),
                    (cx, cy + 1),
                ] {
                    if nx >= map_width || ny >= map_height {
                        continue;
                    }
                    let index = ny * map_width + nx;
                    if !visited[index] && map[index] >= DETECTOR_THRESHOLD {
                        visited[index] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
            if component.pixels >= MIN_COMPONENT_PIXELS {
                boxes.push(component);
            }
        }
    }

    boxes.sort_by_key(|region| (region.y1, region.x1));
    boxes.truncate(MAX_REGIONS);
    Ok(boxes
        .iter()
        .map(|region| recognition_crop(region, &boxes, (map_width, map_height), image.dimensions()))
        .collect())
}

fn recognition_width(crop: &RgbImage) -> (usize, usize) {
    let scale = RECOGNIZER_HEIGHT as f32 / crop.height().max(1) as f32;
    let scaled = (crop.width().max(1) as f32 * scale).round() as usize;
    // Bound allocations and the number of shapes used by the runtime.
    let tensor_width = RECOGNIZER_WIDTH_BUCKETS
        .into_iter()
        .find(|width| *width >= scaled)
        .unwrap_or(RECOGNIZER_WIDTH_BUCKETS[RECOGNIZER_WIDTH_BUCKETS.len() - 1]);
    (scaled.clamp(1, tensor_width), tensor_width)
}

fn recognizer_tensor(crop: &RgbImage) -> (usize, Vec<f32>) {
    let (resized_width, tensor_width) = recognition_width(crop);
    let resized = image::imageops::resize(
        crop,
        resized_width as u32,
        RECOGNIZER_HEIGHT as u32,
        FilterType::Triangle,
    );
    let plane = RECOGNIZER_HEIGHT * tensor_width;
    let mut values = vec![0.0_f32; plane * 3];
    for y in 0..RECOGNIZER_HEIGHT {
        for x in 0..resized_width {
            let pixel = resized.get_pixel(x as u32, y as u32);
            let index = y * tensor_width + x;
            for channel in 0..3 {
                values[index + plane * channel] = f32::from(pixel[channel]) / 127.5 - 1.0;
            }
        }
    }
    (tensor_width, values)
}

fn recognize_region(session: &mut Session, crop: &RgbImage) -> Result<(String, f32), String> {
    let (tensor_width, values) = recognizer_tensor(crop);
    let tensor = ort::value::Tensor::from_array((
        [1usize, 3, RECOGNIZER_HEIGHT, tensor_width],
        values.into_boxed_slice(),
    ))
    .map_err(|e| e.to_string())?;
    let outputs = session
        .run(ort::inputs![tensor])
        .map_err(|e| format!("OCR recognition failed: {e}"))?;
    if outputs.len() != 1 {
        return Err("OCR recognizer returned an unexpected output count".into());
    }
    let (shape, data) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("OCR recognizer output is not float32: {e}"))?;
    decode_recognizer_output(data, shape)
}

fn decode_recognizer_output(data: &[f32], shape: &[i64]) -> Result<(String, f32), String> {
    let [1, steps, classes] = *shape else {
        return Err("OCR recognizer must return a single CTC sequence".into());
    };
    let characters = OCR_CHARS.as_bytes();
    let expected_classes = characters.len() + 1;
    if classes != expected_classes as i64
        || steps <= 0
        || usize::try_from(steps)
            .ok()
            .and_then(|count| count.checked_mul(expected_classes))
            != Some(data.len())
    {
        return Err("OCR recognizer output does not match the pinned class table".into());
    }
    let mut previous = usize::MAX;
    let mut text = String::new();
    let mut confidence_sum = 0.0_f32;
    let mut confidence_count = 0usize;
    // Both trailing classes represent a space. Across a run of CTC blanks,
    // combine their probability of appearing at least once. Require support
    // at multiple steps so a single ambiguous blank cannot split a word.
    let mut blank_steps = 0;
    let mut space_votes = 0;
    let mut no_space = 1.0_f32;
    for row in data.chunks_exact(expected_classes) {
        let (class, score) = row
            .iter()
            .copied()
            .enumerate()
            .max_by(|left, right| left.1.total_cmp(&right.1))
            .ok_or("OCR recognizer returned an empty timestep")?;
        if class == 0 {
            let space = row[expected_classes - 2] + row[expected_classes - 1];
            blank_steps += 1;
            space_votes += usize::from(space >= 0.10);
            no_space *= 1.0 - space;
        } else if class != previous {
            let next = characters[class - 1];
            let space_confidence = 1.0 - no_space;
            if blank_steps >= 3
                && space_votes >= 2
                && space_confidence >= 0.35
                && next.is_ascii_alphabetic()
                && text.as_bytes().last().is_some_and(|last| {
                    last.is_ascii_alphabetic() && !last.eq_ignore_ascii_case(&next)
                })
            {
                text.push(' ');
                confidence_sum += space_confidence;
                confidence_count += 1;
            }
            blank_steps = 0;
            space_votes = 0;
            no_space = 1.0;
            text.push(char::from(next));
            confidence_sum += score;
            confidence_count += 1;
        }
        previous = class;
    }
    let confidence = if confidence_count == 0 {
        0.0
    } else {
        confidence_sum / confidence_count as f32
    };
    Ok((text.trim().to_string(), confidence))
}

fn process_photo(
    detector: &mut Session,
    recognizer: &mut Session,
    root: &str,
    path: &str,
) -> Result<(i64, Vec<OcrRegion>), String> {
    process_photo_checked(detector, recognizer, root, path, |_| Ok(()))
}
fn process_photo_checked(
    detector: &mut Session,
    recognizer: &mut Session,
    root: &str,
    path: &str,
    mut check: impl FnMut(WorkCheckpoint) -> Result<(), String>,
) -> Result<(i64, Vec<OcrRegion>), String> {
    check(WorkCheckpoint::Decode)?;
    let source = crate::safe_media_path(root, path)?;
    let modified = modified_unix(&source)?;
    let image = crate::image_decode::decode(&source)?;
    check(WorkCheckpoint::Detection)?;
    let rgb = image.to_rgb8();
    let boxes = detect_regions(detector, &image)?;
    check(WorkCheckpoint::DetectionFinished)?;
    let regions = crate::ai_runtime::collect_checked(boxes, &mut check, |(x1, y1, x2, y2)| {
        if x2 <= x1 || y2 <= y1 {
            return Ok(None);
        }
        let crop = image::imageops::crop_imm(&rgb, x1, y1, x2 - x1, y2 - y1).to_image();
        let (text, confidence) = recognize_region(recognizer, &crop)?;
        if text.is_empty() {
            return Ok(None);
        }
        Ok(Some(OcrRegion {
            x: x1 as f32,
            y: y1 as f32,
            width: (x2 - x1) as f32,
            height: (y2 - y1) as f32,
            text,
            confidence,
        }))
    })?;
    check(WorkCheckpoint::Finished)?;
    Ok((modified, regions))
}

fn index_is_current(
    db: &Connection,
    root: &str,
    path: &str,
    modified: i64,
    detector_key: &str,
    recognizer_key: &str,
    version: &str,
) -> Result<bool, String> {
    if !crate::source_version::matches(db, root, path, version)? {
        return Ok(false);
    }
    db.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM ocr_index
            WHERE root=?1 AND path=?2 AND modified_unix=?3
              AND detector_key=?4 AND recognizer_key=?5
        )",
        params![root, path, modified, detector_key, recognizer_key],
        |row| row.get::<_, i64>(0),
    )
    .map(|value| value != 0)
    .map_err(|e| e.to_string())
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)] // Publication includes the captured source version.
fn store_result(
    db: &Connection,
    root: &str,
    path: &str,
    modified: i64,
    detector_key: &str,
    recognizer_key: &str,
    regions: &[OcrRegion],
    version: &str,
) -> Result<(), String> {
    OcrPublication {
        root,
        path,
        modified,
        detector_key,
        recognizer_key,
        regions,
        version,
    }
    .stage(db)?
    .commit()
}
struct OcrPublication<'a> {
    root: &'a str,
    path: &'a str,
    modified: i64,
    detector_key: &'a str,
    recognizer_key: &'a str,
    regions: &'a [OcrRegion],
    version: &'a str,
}
struct PreparedOcrPublication<'db> {
    transaction: rusqlite::Transaction<'db>,
}
impl PreparedOcrPublication<'_> {
    fn commit(self) -> Result<(), String> {
        self.transaction.commit().map_err(|e| e.to_string())
    }
    fn commit_if_current(self, fence: &crate::ai_index::GenerationFence) -> Result<bool, String> {
        fence
            .commit(|| self.commit())
            .map(|result| result.is_some())
    }
}
impl OcrPublication<'_> {
    fn stage<'db>(&self, db: &'db Connection) -> Result<PreparedOcrPublication<'db>, String> {
        let Self {
            root,
            path,
            modified,
            detector_key,
            recognizer_key,
            regions,
            version,
        } = *self;
        let transaction = db.unchecked_transaction().map_err(|e| e.to_string())?;
        let db = &transaction;
        let text = regions
            .iter()
            .map(|region| region.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let regions_json = serde_json::to_string(regions).map_err(|e| e.to_string())?;
        db.execute(
        "INSERT INTO ocr_index(root,path,modified_unix,detector_key,recognizer_key,text,regions_json)
         VALUES(?1,?2,?3,?4,?5,?6,?7)
         ON CONFLICT(root,path) DO UPDATE SET
           modified_unix=excluded.modified_unix,
           detector_key=excluded.detector_key,
           recognizer_key=excluded.recognizer_key,
           text=excluded.text,
           regions_json=excluded.regions_json",
        params![
            root,
            path,
            modified,
            detector_key,
            recognizer_key,
            text,
            regions_json
        ],
    )
    .map_err(|e| e.to_string())?;
        crate::source_version::publish(db, root, path, version)?;
        Ok(PreparedOcrPublication { transaction })
    }
}
#[cfg(test)]
#[path = "ai_ocr_publication_tests.rs"]
mod publication_tests;

fn index_batch_blocking(
    root: String,
    paths: Vec<String>,
    device: Option<String>,
    batch: crate::ai_batch::Batch,
    workspace: String,
) -> Result<OcrBatchResult, String> {
    use crate::ai_index::{ManualBatchPolicy, ManualImage};
    let mut result = OcrBatchResult {
        requested: paths.len(),
        cancelled: 0,
        indexed: 0,
        skipped: 0,
        failed: 0,
        regions: 0,
        errors: Vec::new(),
    };
    let Some((_residency, startup)) = batch.start() else {
        result.cancelled = result.requested;
        return Ok(result);
    };
    let policy = match ManualBatchPolicy::start(workspace, &root) {
        Ok(policy) => policy,
        Err(error) => {
            result.failed = result.requested;
            result.errors.push(error);
            return Ok(result);
        }
    };
    let (mut detector, mut recognizer, detector_key, recognizer_key) = sessions(device.as_deref())?;
    let db = database()?;
    drop(startup);
    for (index, path) in paths.into_iter().enumerate() {
        let Some(_unit) = batch.unit() else {
            result.cancelled = result.requested - index;
            break;
        };
        let (source, publication) = match policy.image(&root, &path) {
            ManualImage::Allowed(source, publication) => (source, publication),
            ManualImage::Rejected(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
            ManualImage::Stop(error) => {
                result.failed += result.requested - index;
                result.errors.push(error);
                break;
            }
        };
        let modified = match modified_unix(&source) {
            Ok(value) => value,
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
        };
        let version = match crate::source_version::capture(&root, &path) {
            Ok(version) => version,
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
        };
        match index_is_current(
            &db,
            &root,
            &path,
            modified,
            &detector_key,
            &recognizer_key,
            &version,
        ) {
            Ok(true) => {
                result.skipped += 1;
                continue;
            }
            Ok(false) => {}
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
        }
        match process_photo(&mut detector, &mut recognizer, &root, &path) {
            Ok((processed_modified, regions)) => {
                let write = OcrPublication {
                    root: &root,
                    path: &path,
                    modified: processed_modified,
                    detector_key: &detector_key,
                    recognizer_key: &recognizer_key,
                    regions: &regions,
                    version: &version,
                }
                .stage(&db)
                .and_then(|prepared| {
                    let _committing =
                        crate::ai_index::commit_slot(&root, &path, &version, || false)?;
                    publication.commit(|| prepared.commit())
                });
                if let Err(error) = write {
                    result.failed += 1;
                    result.errors.push(format!("{path}: {error}"));
                } else {
                    result.indexed += 1;
                    result.regions += regions.len();
                }
            }
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
            }
        }
    }
    Ok(result)
}

#[tauri::command]
pub async fn ai_index_ocr_batch(
    root: String,
    paths: Vec<String>,
    device: Option<String>,
    job_id: Option<String>,
) -> Result<OcrBatchResult, String> {
    crate::ai_runtime::normalized_device(device.as_deref())?;
    let batch = crate::ai_batch::Batch::claim(job_id.as_deref())?;
    let workspace = crate::ai_index::ManualBatchPolicy::capture_workspace(&root, &paths)?;
    if paths.is_empty() || paths.len() > MAX_BATCH {
        return Err(format!(
            "Select between 1 and {MAX_BATCH} photos per OCR indexing batch"
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        index_batch_blocking(root, paths, device, batch, workspace)
    })
    .await
    .map_err(|e| format!("OCR indexing worker failed: {e}"))?
}

#[tauri::command]
pub async fn ai_ocr_photo(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<OcrPhotoResult, String> {
    crate::ai_runtime::normalized_device(device.as_deref())?;
    crate::ai_work_gate::direct(move || {
        let (mut detector, mut recognizer, _, _) = sessions(device.as_deref())?;
        let (_, regions) = process_photo(&mut detector, &mut recognizer, &root, &path)?;
        let text = regions
            .iter()
            .map(|region| region.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        Ok(OcrPhotoResult {
            root,
            path,
            text,
            regions,
        })
    })
    .await
}

#[cfg(test)]
pub(crate) fn bundled_inference_acceptance() -> Result<(), String> {
    let (mut detector, mut recognizer, _, _) = sessions(Some("cpu"))?;
    let image =
        image::DynamicImage::ImageRgb8(RgbImage::from_pixel(320, 192, image::Rgb([240, 240, 240])));
    let _ = detect_regions(&mut detector, &image)?;
    let crop = RgbImage::from_pixel(160, 48, image::Rgb([240, 240, 240]));
    let (_, confidence) = recognize_region(&mut recognizer, &crop)?;
    if !confidence.is_finite() {
        return Err("Bundled OCR inference failed".into());
    }
    Ok(())
}

#[cfg(test)]
#[path = "ai_ocr_tile_probe.rs"]
mod tile_probe;
#[cfg(test)]
pub(crate) use tile_probe::tile_quality_report;

#[cfg(test)]
pub(crate) fn compare_providers(
    cpu: &mut (Session, Session),
    auto: &mut (Session, Session),
    (root, path): (&str, &str),
    check_cancel: bool,
) -> serde_json::Value {
    let run = |(detector, secondary): &mut (Session, Session)| {
        if check_cancel {
            let cancelled = process_photo_checked(detector, secondary, root, path, |point| {
                if point == WorkCheckpoint::DetectionFinished {
                    Err("cancelled".into())
                } else {
                    Ok(())
                }
            });
            assert_eq!(cancelled.err().as_deref(), Some("cancelled"));
        }
        let start = std::time::Instant::now();
        let (_, records) =
            process_photo_checked(detector, secondary, root, path, |_| Ok(())).unwrap();
        (start.elapsed().as_micros(), records)
    };
    let (cpu_micros, a) = run(cpu);
    let (auto_micros, b) = run(auto);
    let same_text = a.iter().map(|r| &r.text).eq(b.iter().map(|r| &r.text));
    serde_json::json!({"cpuMicros":cpu_micros,"autoMicros":auto_micros,
        "cpuCount":a.len(),"autoCount":b.len(),"sameText":same_text,"cancelChecked":check_cancel})
}

#[cfg(test)]
pub(crate) fn quality_report(
    root: &Path,
    fixtures: &[&crate::ai_quality_tests::QualityFixture],
    device: &str,
) -> Result<serde_json::Value, String> {
    let (mut detector, mut recognizer, detector_key, recognizer_key) = sessions(Some(device))?;
    let mut observations = Vec::new();
    for fixture in fixtures {
        let expected = fixture
            .expected
            .as_ref()
            .ok_or("Missing OCR reference tokens")?;
        let path = root.join(&fixture.file);
        let (_, regions) = process_photo(
            &mut detector,
            &mut recognizer,
            root.to_str().unwrap(),
            path.to_str().unwrap(),
        )?;
        let recognized: Vec<_> = regions.iter().map(|region| region.text.as_str()).collect();
        let words: std::collections::HashSet<_> = recognized
            .iter()
            .flat_map(|line| line.split_whitespace())
            .map(|word| {
                word.trim_matches(|c: char| !c.is_ascii_alphanumeric())
                    .to_ascii_uppercase()
            })
            .collect();
        let missing: Vec<_> = expected
            .iter()
            .filter(|word| !words.contains(*word))
            .collect();
        observations.push(serde_json::json!({
            "id": fixture.id, "expected": expected, "recognized": recognized, "missing": missing,
            "regions": regions
        }));
    }
    Ok(serde_json::json!({
        "detectorKey": detector_key, "recognizerKey": recognizer_key, "observations": observations
    }))
}

#[tauri::command]
pub fn ai_search_ocr(
    roots: Vec<String>,
    query: String,
    limit: usize,
) -> Result<Vec<OcrSearchMatch>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("Enter text to search for in indexed photos".into());
    }
    let (_, recognizer_key) = crate::ai_models::validate_supported_ocr_bundle()?;
    let db = database()?;
    crate::search_providers::attach_current(&db, &crate::index::current_database_path()?)?;
    crate::search_providers::prepare_scope(&db, &crate::ai_index::active_exclusions()?)?;
    search_index(&db, &roots, query, &recognizer_key, limit)
}
fn search_index(
    db: &Connection,
    roots: &[String],
    query: &str,
    recognizer_key: &str,
    limit: usize,
) -> Result<Vec<OcrSearchMatch>, String> {
    let pattern = format!(
        "%{}%",
        query
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );
    let mut statement = db
        .prepare(
            "SELECT a.root,a.path,a.text FROM ocr_index a JOIN visible_media m ON m.root=a.root AND m.path=a.path AND m.modified_unix=a.modified_unix JOIN ai_source_versions sv ON sv.root=a.root AND sv.path=a.path AND sv.version=m.source_version
             WHERE recognizer_key=?1 AND text LIKE ?2 ESCAPE '\\' AND a.root IN (SELECT value FROM json_each(?4))
             ORDER BY a.modified_unix DESC
             LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;
    let allowed: std::collections::HashSet<String> = roots.iter().cloned().collect();
    let rows = statement
        .query_map(
            params![
                recognizer_key,
                pattern,
                limit.clamp(1, 100) as i64,
                serde_json::to_string(&roots).map_err(|e| e.to_string())?
            ],
            |row| {
                Ok(OcrSearchMatch {
                    root: row.get(0)?,
                    path: row.get(1)?,
                    text: row.get(2)?,
                })
            },
        )
        .map_err(|e| e.to_string())?;
    let mut matches = Vec::new();
    for row in rows {
        let item = row.map_err(|e| e.to_string())?;
        if allowed.contains(&item.root) {
            matches.push(item);
        }
    }
    Ok(matches)
}

/// A service pass retains its validated model sessions across images.
pub(crate) struct IndexWorker {
    db: Connection,
    first: Session,
    second: Session,
    first_key: String,
    second_key: String,
}
impl IndexWorker {
    pub(crate) fn new(
        device: &str,
        fence: &crate::ai_index::GenerationFence,
    ) -> Result<Self, String> {
        let (first, second, first_key, second_key) =
            sessions_checked(Some(device), |_| fence.inference_checkpoint())?;
        fence.check()?;
        Ok(Self {
            db: database()?,
            first,
            second,
            first_key,
            second_key,
        })
    }
    pub(crate) fn process(
        &mut self,
        root: &str,
        path: &str,
        modified: i64,
        bytes: u64,
        fence: &crate::ai_index::GenerationFence,
    ) -> Result<bool, String> {
        if fence.cancelled() {
            return Ok(false);
        }
        let version = crate::source_version::capture(root, path)?;
        crate::ai_index::verify_source(root, path, modified, bytes)?;
        if index_is_current(
            &self.db,
            root,
            path,
            modified,
            &self.first_key,
            &self.second_key,
            &version,
        )? {
            return Ok(true);
        }
        let (processed, records) =
            process_photo_checked(&mut self.first, &mut self.second, root, path, |_| {
                fence.inference_checkpoint()
            })?;
        if fence.cancelled() {
            return Ok(false);
        }
        crate::ai_index::verify_source(root, path, modified, bytes)?;
        if processed != modified {
            return Err("The source changed during indexing; Sync the library again".into());
        }
        let prepared = OcrPublication {
            root,
            path,
            modified,
            detector_key: &self.first_key,
            recognizer_key: &self.second_key,
            regions: &records,
            version: &version,
        }
        .stage(&self.db)?;
        let Some(_committing) =
            crate::ai_index::commit_slot(root, path, &version, || fence.cancelled())?
        else {
            return Ok(false);
        };
        prepared.commit_if_current(fence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_ocr_construction_stops_before_model_or_database_access() {
        let (fence, invalidate) = crate::ai_index::test_generation_fence();
        invalidate();
        assert_eq!(
            IndexWorker::new("cpu", &fence).err().unwrap(),
            "AI indexing generation cancelled"
        );
        assert!(sessions_checked(Some("cuda"), |_| panic!("invalid device"))
            .err()
            .unwrap()
            .contains("preference"));
    }
    #[test]
    #[ignore = "prepared local OCR models; generated PNG only"]
    fn checked_ocr_model_and_detection_cancellation_acceptance() {
        crate::ai_models::configure_bundled_directory(
            std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY")
                .expect("staged bundle")
                .into(),
        );
        let mut loading = Vec::new();
        let error = sessions_checked(Some("cpu"), |point| {
            loading.push(point);
            if point == WorkCheckpoint::Secondary {
                Err("cancel recognizer loading".into())
            } else {
                Ok(())
            }
        })
        .err()
        .unwrap();
        assert_eq!(error, "cancel recognizer loading");
        assert!(!loading.contains(&WorkCheckpoint::Ready));
        let (mut first, mut second, _, _) = sessions(Some("cpu")).unwrap();
        let folder = std::env::temp_dir().join(format!(
            "openphoto-ocr-checkpoints-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir(&folder).unwrap();
        let file = folder.join("synthetic.png");
        RgbImage::from_pixel(320, 192, image::Rgb([240, 240, 240]))
            .save(&file)
            .unwrap();
        let before = std::fs::read(&file).unwrap();
        let (fence, invalidate) = crate::ai_index::test_generation_fence();
        let mut points = Vec::new();
        let error = process_photo_checked(
            &mut first,
            &mut second,
            folder.to_str().unwrap(),
            file.to_str().unwrap(),
            |point| {
                points.push(point);
                if point == WorkCheckpoint::DetectionFinished {
                    invalidate();
                }
                fence.check()
            },
        )
        .err()
        .unwrap();
        assert_eq!(error, "AI indexing generation cancelled");
        assert!(!points.contains(&WorkCheckpoint::Item));
        process_photo(
            &mut first,
            &mut second,
            folder.to_str().unwrap(),
            file.to_str().unwrap(),
        )
        .unwrap();
        let (_, confidence) = recognize_region(
            &mut second,
            &RgbImage::from_pixel(160, 48, image::Rgb([240, 240, 240])),
        )
        .unwrap();
        assert!(confidence.is_finite());
        assert_eq!(std::fs::read(&file).unwrap(), before);
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn search_scopes_before_limit_and_treats_wildcards_and_backslashes_literally() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE ocr_index(root TEXT,path TEXT,text TEXT,recognizer_key TEXT,modified_unix INTEGER);").unwrap();
        for index in 0..110 {
            db.execute(
                "INSERT INTO ocr_index VALUES('other',?1,'invoice','key',1000)",
                [index.to_string()],
            )
            .unwrap();
        }
        db.execute(
            "INSERT INTO ocr_index VALUES('current','one','invoice C:\\_100%','key',1)",
            [],
        )
        .unwrap();
        crate::source_version::initialize(&db).unwrap();
        db.execute_batch("ATTACH DATABASE ':memory:' AS current_media; CREATE TABLE current_media.media(root TEXT,path TEXT,modified_unix INTEGER,source_version TEXT); INSERT INTO current_media.media VALUES('current','one',1,'fixture-v1'); INSERT INTO ai_source_versions VALUES('current','one','fixture-v1');").unwrap();
        crate::search_providers::prepare_scope(&db, &[]).unwrap();
        let roots = vec!["current".into()];
        assert_eq!(
            search_index(&db, &roots, "invoice", "key", 1)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            search_index(&db, &roots, "C:\\_100%", "key", 10)
                .unwrap()
                .len(),
            1
        );
        assert!(search_index(&db, &roots, "C:\\_101%", "key", 10)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn ocr_publication_replaces_text_only_for_the_captured_source() {
        let folder = std::env::temp_dir().join(format!(
            "openphoto-ocr-version-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("photo.jpg");
        std::fs::write(&file, b"first").unwrap();
        let root = folder.to_str().unwrap();
        let path = file.to_str().unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE ocr_index(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,recognizer_key TEXT,text TEXT,regions_json TEXT,PRIMARY KEY(root,path));").unwrap();
        crate::source_version::initialize(&db).unwrap();
        let before = crate::source_version::capture(root, path).unwrap();
        let region = |text: &str| OcrRegion {
            x: 0.,
            y: 0.,
            width: 1.,
            height: 1.,
            text: text.into(),
            confidence: 1.,
        };
        store_result(
            &db,
            root,
            path,
            10,
            "detector",
            "recognizer",
            &[region("old text")],
            &before,
        )
        .unwrap();
        std::fs::write(&file, b"other").unwrap();
        let after = crate::source_version::capture(root, path).unwrap();
        assert!(!index_is_current(&db, root, path, 10, "detector", "recognizer", &after).unwrap());
        assert!(store_result(
            &db,
            root,
            path,
            10,
            "detector",
            "recognizer",
            &[region("wrong text")],
            &before
        )
        .is_err());
        let text: String = db
            .query_row("SELECT text FROM ocr_index", [], |r| r.get(0))
            .unwrap();
        assert_eq!(text, "old text");
        store_result(
            &db,
            root,
            path,
            10,
            "detector",
            "recognizer",
            &[region("new text")],
            &after,
        )
        .unwrap();
        let text: String = db
            .query_row("SELECT text FROM ocr_index", [], |r| r.get(0))
            .unwrap();
        assert_eq!(text, "new text");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn english_dictionary_contract_is_stable() {
        assert_eq!(OCR_CHARS.chars().count(), 96);
        assert_eq!(OCR_CHARS.chars().next(), Some('0'));
        assert!(OCR_CHARS.ends_with("  "));
    }

    #[test]
    fn decoder_preserves_both_space_classes_and_ctc_repeated_letters() {
        let classes = OCR_CHARS.len() + 1;
        let letter = |c| OCR_CHARS.find(c).unwrap() + 1;
        let labels = [
            letter('A'),
            95,
            95,
            letter('B'),
            96,
            letter('O'),
            0,
            letter('O'),
        ];
        let mut data = vec![0.; labels.len() * classes];
        for (step, class) in labels.into_iter().enumerate() {
            data[step * classes + class] = 0.9;
        }
        let shape = [1, labels.len() as i64, classes as i64];
        let (text, confidence) = decode_recognizer_output(&data, &shape).unwrap();
        assert_eq!(text, "A B OO");
        assert!((confidence - 0.9).abs() < 1e-6);
        assert!(decode_recognizer_output(&data, &[1, labels.len() as i64, 96]).is_err());
    }

    #[test]
    fn decoder_combines_space_evidence_only_across_supported_letter_gaps() {
        let classes = OCR_CHARS.len() + 1;
        let decode = |before: char, after: char, gaps: &[f32]| {
            let mut data = vec![0.; (gaps.len() + 2) * classes];
            data[OCR_CHARS.find(before).unwrap() + 1] = 1.0;
            for (i, &p) in gaps.iter().enumerate() {
                let start = (i + 1) * classes;
                data[start] = 1.0 - p;
                data[start + classes - 2] = p / 2.0;
                data[start + classes - 1] = p / 2.0;
            }
            data[(gaps.len() + 1) * classes + OCR_CHARS.find(after).unwrap() + 1] = 1.0;
            decode_recognizer_output(&data, &[1, gaps.len() as i64 + 2, classes as i64]).unwrap()
        };
        let supported = &[0.2, 0.1, 0.2];
        let (text, confidence) = decode('X', 'Y', supported);
        assert_eq!(text, "X Y");
        assert!((confidence - (2.0 + 0.424) / 3.0).abs() < 1e-6);
        assert_eq!(decode('X', 'Y', &[0.0, 0.45, 0.0]).0, "XY");
        assert_eq!(decode('X', 'Y', &[0.1, 0.1, 0.1]).0, "XY");
        assert_eq!(decode('X', 'Y', &[0.3, 0.3]).0, "XY");
        assert_eq!(decode('O', 'O', supported).0, "OO");
        assert_eq!(decode('A', '3', supported).0, "A3");
        assert_eq!(decode('.', 'Z', supported).0, ".Z");
        assert_eq!(decode('A', ' ', supported).0, "A");
    }

    #[test]
    fn recognizer_tensor_uses_bounded_widths_and_preserves_wide_glyph_geometry() {
        let image = RgbImage::from_pixel(100, 40, image::Rgb([255, 255, 255]));
        let (width, tensor) = recognizer_tensor(&image);
        assert_eq!(width, RECOGNIZER_WIDTH);
        assert_eq!(tensor.len(), 3 * RECOGNIZER_HEIGHT * width);
        let wide = RgbImage::from_pixel(900, 90, image::Rgb([255, 255, 255]));
        assert_eq!(recognition_width(&wide), (480, 480));
        let (width, tensor) = recognizer_tensor(&wide);
        assert_eq!(width, 480);
        assert_eq!(tensor.len(), 3 * RECOGNIZER_HEIGHT * width);
        assert_eq!(recognition_width(&RgbImage::new(2_000, 10)), (960, 960));
    }

    #[test]
    fn wide_text_expands_vertically_without_taking_neighboring_lines() {
        let line = HeatBox {
            x1: 100,
            y1: 100,
            x2: 399,
            y2: 119,
            pixels: 100,
        };
        let above = HeatBox {
            y1: 76,
            y2: 89,
            ..line
        };
        let below = HeatBox {
            y1: 130,
            y2: 149,
            ..line
        };
        let separate_column = HeatBox {
            x1: 410,
            x2: 470,
            ..below
        };
        let bounds = |region, neighbors: &[HeatBox]| {
            recognition_crop(region, neighbors, (500, 400), (500, 400))
        };
        assert_eq!(bounds(&line, &[separate_column]), (76, 84, 424, 136));
        assert_eq!(bounds(&line, &[above, below]), (76, 95, 424, 125));
        let short = HeatBox { x2: 139, ..line };
        assert_eq!(bounds(&short, &[]), (96, 96, 144, 124));
    }
}
