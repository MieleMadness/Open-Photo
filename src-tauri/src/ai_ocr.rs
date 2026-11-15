//! English-first local OCR using pinned PP-OCR mobile detector + recognizer models.
//! OCR text is stored in local application data; original media remains read-only.
use crate::ai_runtime::RecoverableSession as Session;
use image::{imageops::FilterType, GenericImageView, RgbImage};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{collections::VecDeque, path::Path, time::UNIX_EPOCH};

const DETECTOR_SIZE: usize = 640;
const DETECTOR_THRESHOLD: f32 = 0.30;
const MIN_COMPONENT_PIXELS: usize = 18;
const MAX_REGIONS: usize = 64;
const RECOGNIZER_HEIGHT: usize = 48;
const RECOGNIZER_WIDTH: usize = 320;
const MAX_BATCH: usize = 256;
const OCR_CHARS: &str =
    "0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_\u{60}abcdefghijklmnopqrstuvwxyz{|}~!\"#$%&'()*+,-./ ";

#[derive(Clone, Serialize)]
pub struct OcrRegion {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    text: String,
    confidence: f32,
    rotation_degrees: u16,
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

fn database() -> Result<Connection, String> {
    let directory = crate::profile::data_directory()?;
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let connection =
        Connection::open(directory.join("ai-ocr.sqlite")).map_err(|e| e.to_string())?;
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
    let (detector_key, recognizer_key) = crate::ai_models::validate_supported_ocr_bundle()?;

    let detector = crate::ai_runtime::RecoverableSession::new("ocr", device)
        .map_err(|e| format!("Cannot load PP-OCR detector: {e}"))?;
    detector.validate(|detector| {
        if detector.inputs().len() != 1 || detector.outputs().len() != 1 {
            return Err("Supported OCR detector must expose one input and one output".into());
        }

        Ok(())
    })?;
    let recognizer = crate::ai_runtime::RecoverableSession::new("ocr_recognizer", device)
        .map_err(|e| format!("Cannot load PP-OCR recognizer: {e}"))?;
    recognizer.validate(|recognizer| {
        if recognizer.inputs().len() != 1 || recognizer.outputs().len() != 1 {
            return Err("Supported OCR recognizer must expose one input and one output".into());
        }

        Ok(())
    })?;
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

fn detect_regions(
    session: &mut Session,
    image: &image::DynamicImage,
) -> Result<Vec<(u32, u32, u32, u32)>, String> {
    let values = detector_tensor(image)?;
    let outputs = session.run_f32(
        [1, 3, DETECTOR_SIZE, DETECTOR_SIZE],
        &values,
        "OCR detector",
    )?;
    if outputs.len() != 1 {
        return Err("OCR detector returned an unexpected output count".into());
    }
    let shape = &outputs[0].shape;
    let data = outputs[0].values.as_slice();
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
    let (source_width, source_height) = image.dimensions();
    let scale_x = source_width as f32 / map_width as f32;
    let scale_y = source_height as f32 / map_height as f32;
    Ok(boxes
        .into_iter()
        .map(|region| {
            // DB maps describe shrunken text interiors. Expand in map coordinates
            // using area/perimeter distance before applying nonuniform source scales.
            // Axis-aligned approximation of DB postprocessing's polygon unclip.
            let width = (region.x2 - region.x1 + 1) as f32;
            let height = (region.y2 - region.y1 + 1) as f32;
            let padding_x = (width * height * 1.5 / (2.0 * (width + height))).max(2.0);
            let padding_y = padding_x;
            let x1 = ((region.x1 as f32 - padding_x).max(0.0) * scale_x) as u32;
            let y1 = ((region.y1 as f32 - padding_y).max(0.0) * scale_y) as u32;
            let x2 = (((region.x2 + 1) as f32 + padding_x).min(map_width as f32) * scale_x).ceil()
                as u32;
            let y2 = (((region.y2 + 1) as f32 + padding_y).min(map_height as f32) * scale_y).ceil()
                as u32;
            (
                x1.min(source_width.saturating_sub(1)),
                y1.min(source_height.saturating_sub(1)),
                x2.min(source_width).max(x1 + 1),
                y2.min(source_height).max(y1 + 1),
            )
        })
        .collect())
}

fn recognizer_tensor(crop: &RgbImage) -> Vec<f32> {
    let width = crop.width().max(1);
    let height = crop.height().max(1);
    let scale = RECOGNIZER_HEIGHT as f32 / height as f32;
    let resized_width = ((width as f32 * scale).round() as usize).clamp(1, RECOGNIZER_WIDTH);
    let resized = image::imageops::resize(
        crop,
        resized_width as u32,
        RECOGNIZER_HEIGHT as u32,
        FilterType::Triangle,
    );
    let plane = RECOGNIZER_HEIGHT * RECOGNIZER_WIDTH;
    let mut values = vec![0.0_f32; plane * 3];
    for y in 0..RECOGNIZER_HEIGHT {
        for x in 0..resized_width {
            let pixel = resized.get_pixel(x as u32, y as u32);
            let index = y * RECOGNIZER_WIDTH + x;
            for channel in 0..3 {
                values[index + plane * channel] = f32::from(pixel[channel]) / 127.5 - 1.0;
            }
        }
    }
    values
}

fn recognize_region(session: &mut Session, crop: &RgbImage) -> Result<(String, f32), String> {
    let values = recognizer_tensor(crop);
    let outputs = session.run_f32(
        [1, 3, RECOGNIZER_HEIGHT, RECOGNIZER_WIDTH],
        &values,
        "OCR recognizer",
    )?;
    if outputs.len() != 1 {
        return Err("OCR recognizer returned an unexpected output count".into());
    }
    let shape = &outputs[0].shape;
    let data = outputs[0].values.as_slice();
    let dims: Vec<usize> = shape.iter().map(|value| *value as usize).collect();
    if dims.len() < 2 {
        return Err("OCR recognizer output shape is invalid".into());
    }
    let classes = *dims.last().ok_or("Missing OCR class dimension")?;
    if classes < 2 || data.len() % classes != 0 {
        return Err("OCR recognizer output classes are invalid".into());
    }
    let steps = data.len() / classes;
    let characters: Vec<char> = OCR_CHARS.chars().collect();
    let mut previous = usize::MAX;
    let mut text = String::new();
    let mut confidence_sum = 0.0_f32;
    let mut confidence_count = 0usize;
    for step in 0..steps {
        let row = &data[step * classes..(step + 1) * classes];
        let (class, score) = row
            .iter()
            .copied()
            .enumerate()
            .max_by(|left, right| left.1.total_cmp(&right.1))
            .ok_or("OCR recognizer returned an empty timestep")?;
        if class != 0 && class != previous {
            if let Some(character) = characters.get(class - 1) {
                text.push(*character);
                confidence_sum += score;
                confidence_count += 1;
            }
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

fn recognize_image(
    detector: &mut Session,
    recognizer: &mut Session,
    image: &image::DynamicImage,
) -> Result<Vec<OcrRegion>, String> {
    let rgb = image.to_rgb8();
    let boxes = detect_regions(detector, image)?;
    let mut regions = Vec::new();
    for (x1, y1, x2, y2) in boxes {
        if x2 <= x1 || y2 <= y1 {
            continue;
        }
        let crop = image::imageops::crop_imm(&rgb, x1, y1, x2 - x1, y2 - y1).to_image();
        let (text, confidence) = recognize_region(recognizer, &crop)?;
        if text.is_empty() {
            continue;
        }
        regions.push(OcrRegion {
            x: x1 as f32,
            y: y1 as f32,
            width: (x2 - x1) as f32,
            height: (y2 - y1) as f32,
            text,
            confidence,
            rotation_degrees: 0,
        });
    }
    Ok(regions)
}

fn may_probe_rotations(width: u32, height: u32, has_text: bool) -> bool {
    !has_text && width > 0 && height > 0 && u64::from(width) * u64::from(height) <= 8_000_000
}

fn orientation_score(regions: &[OcrRegion]) -> Option<f64> {
    if regions.is_empty()
        || regions
            .iter()
            .any(|r| !r.confidence.is_finite() || r.confidence < 0.90 || r.confidence > 1.0)
    {
        return None;
    }
    let mut count = 0usize;
    let mut sum = 0.0;
    for region in regions {
        let letters = region
            .text
            .chars()
            .filter(|c| c.is_alphanumeric())
            .count()
            .min(64);
        count += letters;
        sum += f64::from(region.confidence) * letters as f64;
    }
    (count >= 3).then(|| sum / count as f64)
}

fn map_quarter_region(
    mut region: OcrRegion,
    rotation: u16,
    width: u32,
    height: u32,
) -> Option<OcrRegion> {
    let (x, y, w, h) = match rotation {
        90 => (
            region.y,
            height as f32 - region.x - region.width,
            region.height,
            region.width,
        ),
        270 => (
            width as f32 - region.y - region.height,
            region.x,
            region.height,
            region.width,
        ),
        _ => return None,
    };
    let x1 = x.clamp(0.0, width as f32);
    let y1 = y.clamp(0.0, height as f32);
    let x2 = (x + w).clamp(0.0, width as f32);
    let y2 = (y + h).clamp(0.0, height as f32);
    if x2 <= x1 || y2 <= y1 {
        return None;
    }
    region.x = x1;
    region.y = y1;
    region.width = x2 - x1;
    region.height = y2 - y1;
    region.rotation_degrees = rotation;
    Some(region)
}

fn process_photo(
    detector: &mut Session,
    recognizer: &mut Session,
    root: &str,
    path: &str,
) -> Result<(i64, Vec<OcrRegion>), String> {
    let source = crate::safe_media_path(root, path)?;
    let modified = modified_unix(&source)?;
    let image = crate::image_decode::decode(&source)?;
    let regions = recognize_image(detector, recognizer, &image)?;
    if !may_probe_rotations(image.width(), image.height(), !regions.is_empty()) {
        return Ok((modified, regions));
    }
    let mut best: Option<(f64, Vec<OcrRegion>)> = None;
    for rotation in [270, 90] {
        let rotated = if rotation == 270 {
            image.rotate270()
        } else {
            image.rotate90()
        };
        let candidate = recognize_image(detector, recognizer, &rotated)?;
        if let Some(score) = orientation_score(&candidate) {
            if best.as_ref().is_none_or(|(previous, _)| score > *previous) {
                let mapped: Vec<_> = candidate
                    .into_iter()
                    .filter_map(|region| {
                        map_quarter_region(region, rotation, image.width(), image.height())
                    })
                    .collect();
                if !mapped.is_empty() {
                    best = Some((score, mapped));
                }
            }
        }
    }
    Ok((modified, best.map_or(regions, |(_, regions)| regions)))
}

fn index_is_current(
    db: &Connection,
    root: &str,
    path: &str,
    modified: i64,
    detector_key: &str,
    recognizer_key: &str,
) -> Result<bool, String> {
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

fn store_result(
    db: &Connection,
    root: &str,
    path: &str,
    modified: i64,
    detector_key: &str,
    recognizer_key: &str,
    regions: &[OcrRegion],
) -> Result<(), String> {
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
    Ok(())
}

fn index_batch_blocking(
    root: String,
    paths: Vec<String>,
    device: Option<String>,
) -> Result<OcrBatchResult, String> {
    let (mut detector, mut recognizer, detector_key, recognizer_key) = sessions(device.as_deref())?;
    let db = database()?;
    let mut result = OcrBatchResult {
        requested: paths.len(),
        indexed: 0,
        skipped: 0,
        failed: 0,
        regions: 0,
        errors: Vec::new(),
    };
    for path in paths {
        let source = match crate::safe_media_path(&root, &path) {
            Ok(source) => source,
            Err(error) => {
                result.failed += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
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
        match index_is_current(&db, &root, &path, modified, &detector_key, &recognizer_key) {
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
                if let Err(error) = store_result(
                    &db,
                    &root,
                    &path,
                    processed_modified,
                    &detector_key,
                    &recognizer_key,
                    &regions,
                ) {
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
) -> Result<OcrBatchResult, String> {
    if paths.is_empty() || paths.len() > MAX_BATCH {
        return Err(format!(
            "Select between 1 and {MAX_BATCH} photos per OCR indexing batch"
        ));
    }
    tauri::async_runtime::spawn_blocking(move || index_batch_blocking(root, paths, device))
        .await
        .map_err(|e| format!("OCR indexing worker failed: {e}"))?
}

#[tauri::command]
pub fn ai_ocr_photo(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<OcrPhotoResult, String> {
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
pub(crate) fn bundled_recovery_acceptance() -> Result<serde_json::Value, String> {
    let image =
        image::DynamicImage::ImageRgb8(RgbImage::from_pixel(320, 192, image::Rgb([240, 240, 240])));
    let crop = RgbImage::from_pixel(160, 48, image::Rgb([240, 240, 240]));
    let (mut cpu_detector, mut cpu_recognizer, _, _) = sessions(Some("cpu"))?;
    let baseline_regions = detect_regions(&mut cpu_detector, &image)?;
    let baseline_text = recognize_region(&mut cpu_recognizer, &crop)?;
    drop(cpu_detector);
    drop(cpu_recognizer);
    let (mut detector, mut recognizer, _, _) = sessions(Some("auto"))?;
    let detector_fault_injected = detector.inject_execution_failure_for_test();
    let recognizer_fault_injected = recognizer.inject_execution_failure_for_test();
    let recovered_regions = detect_regions(&mut detector, &image)?;
    let recovered_text = recognize_region(&mut recognizer, &crop)?;
    let following_text = recognize_region(&mut recognizer, &crop)?;
    if recovered_regions != baseline_regions
        || recovered_text.0 != baseline_text.0
        || (recovered_text.1 - baseline_text.1).abs() > 0.0001
        || following_text.0 != recovered_text.0
        || (following_text.1 - recovered_text.1).abs() > 0.0001
    {
        return Err("Controlled OCR recovery differed from CPU baseline".into());
    }
    if !detector.recovery_exhausted_for_test() || !recognizer.recovery_exhausted_for_test() {
        return Err("OCR recovery must retain CPU state".into());
    }
    Ok(
        serde_json::json!({"detector_fault_injected":detector_fault_injected,"recognizer_fault_injected":recognizer_fault_injected,"detector_regions_match_cpu":true,"recognition_matches_cpu":true,"following_crop_consistent":true,"cpu_state_retained":true,"scope":"Generated blank image/crop; false injection flag means initialization already selected CPU; not OCR accuracy or GPU attribution"}),
    )
}

#[cfg(test)]
pub(crate) fn bundled_provider_diagnostics(output: &std::path::Path) -> serde_json::Value {
    let image =
        image::DynamicImage::ImageRgb8(RgbImage::from_pixel(320, 192, image::Rgb([240, 240, 240])));
    let crop = RgbImage::from_pixel(160, 48, image::Rgb([240, 240, 240]));
    let mut report = serde_json::Map::new();
    for device in ["cpu", "auto"] {
        report.insert(device.into(),serde_json::json!({
            "detector":Session::profile_stage_for_test("ocr",device,&output.join(format!("{device}-ocr-det")),|session| detect_regions(session,&image).map(|_|())),
            "recognizer":Session::profile_stage_for_test("ocr_recognizer",device,&output.join(format!("{device}-ocr-rec")),|session| recognize_region(session,&crop).map(|_|()))
        }));
    }
    serde_json::Value::Object(report)
}

#[cfg(test)]
pub(crate) fn bundled_numerical_diagnostics(
    output: &std::path::Path,
) -> Result<serde_json::Value, String> {
    let image = image::DynamicImage::ImageRgb8(RgbImage::from_fn(320, 192, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, 120])
    }));
    let detector = detector_tensor(&image)?;
    let crop = RgbImage::from_fn(160, 48, |x, y| {
        image::Rgb([((x * 3) % 256) as u8, ((y * 5) % 256) as u8, 120])
    });
    let recognizer = recognizer_tensor(&crop);
    Ok(serde_json::json!({
        "detector":Session::compare_stage_for_test("ocr",[1,3,DETECTOR_SIZE,DETECTOR_SIZE],&detector,output),
        "recognizer":Session::compare_stage_for_test("ocr_recognizer",[1,3,RECOGNIZER_HEIGHT,RECOGNIZER_WIDTH],&recognizer,output)
    }))
}

#[cfg(test)]
pub(crate) fn positive_fixture_diagnostics(root: &Path) -> Result<serde_json::Value, String> {
    let path = root.join("synthetic-exit-123.png");
    let image = crate::image_decode::decode(&path)?;
    if image.width() != 960 || image.height() != 240 {
        return Err("Generated fixture dimensions differ".into());
    }
    let crop = image::imageops::crop_imm(&image.to_rgb8(), 40, 40, 880, 160).to_image();
    let mut report = serde_json::Map::new();
    for device in ["cpu", "auto"] {
        let (mut detector, mut recognizer, _, _) = sessions(Some(device))?;
        let boxes = detect_regions(&mut detector, &image)?;
        let direct = recognize_region(&mut recognizer, &crop)?;
        let (_, regions) = process_photo(
            &mut detector,
            &mut recognizer,
            root.to_str().ok_or("Fixture path encoding")?,
            path.to_str().ok_or("Fixture path encoding")?,
        )?;
        let text = regions
            .iter()
            .map(|region| region.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let normalized: String = text
            .chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_uppercase)
            .collect();
        report.insert(device.into(),serde_json::json!({"boxes":boxes,"direct_crop_text":direct.0,"direct_crop_confidence":direct.1,"regions":regions,"text":text,"normalized":normalized,"matches_expected":normalized=="EXIT123"}));
    }
    Ok(serde_json::Value::Object(report))
}

#[cfg(test)]
pub(crate) fn layout_fixture_diagnostics(
    root: &Path,
    name: &str,
    expected: &str,
    width: u32,
    height: u32,
) -> Result<serde_json::Value, String> {
    let path = root.join(name);
    let image = crate::image_decode::decode(&path)?;
    if image.width() != width || image.height() != height {
        return Err("Fixture dimensions differ".into());
    }
    let mut report = serde_json::Map::new();
    for device in ["cpu", "auto"] {
        let (mut detector, mut recognizer, _, _) = sessions(Some(device))?;
        let (_, regions) = process_photo(
            &mut detector,
            &mut recognizer,
            root.to_str().ok_or("Fixture path encoding")?,
            path.to_str().ok_or("Fixture path encoding")?,
        )?;
        let text = regions
            .iter()
            .map(|region| region.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let normalized: String = text
            .chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_uppercase)
            .collect();
        let bounded = regions.iter().all(|r| {
            r.x >= 0.0
                && r.y >= 0.0
                && r.width > 0.0
                && r.height > 0.0
                && r.x + r.width <= width as f32
                && r.y + r.height <= height as f32
        });
        report.insert(device.into(),serde_json::json!({"text":text,"normalized":normalized,"regions":regions,"bounded":bounded,"matches_expected":normalized==expected&&!text.is_empty()}));
    }
    Ok(serde_json::Value::Object(report))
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
    let pattern = format!("%{}%", query.replace('%', "\\%").replace('_', "\\_"));
    let mut statement = db
        .prepare(
            "SELECT root,path,text FROM ocr_index
             WHERE recognizer_key=?1 AND text LIKE ?2 ESCAPE '\\'
             ORDER BY modified_unix DESC
             LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;
    let allowed: std::collections::HashSet<String> = roots.into_iter().collect();
    let rows = statement
        .query_map(
            params![recognizer_key, pattern, limit.clamp(1, 100) as i64],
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

#[cfg(test)]
mod tests {
    use super::*;

    fn example_region() -> OcrRegion {
        OcrRegion {
            x: 20.0,
            y: 30.0,
            width: 40.0,
            height: 10.0,
            text: "EXIT123".into(),
            confidence: 0.99,
            rotation_degrees: 0,
        }
    }

    #[test]
    fn quarter_turn_boxes_map_to_non_square_source() {
        let right = map_quarter_region(example_region(), 90, 100, 200).unwrap();
        assert_eq!(
            (right.x, right.y, right.width, right.height),
            (30.0, 140.0, 10.0, 40.0)
        );
        let left = map_quarter_region(example_region(), 270, 100, 200).unwrap();
        assert_eq!(
            (left.x, left.y, left.width, left.height),
            (60.0, 20.0, 10.0, 40.0)
        );
        assert_eq!(left.rotation_degrees, 270);
        assert!(map_quarter_region(example_region(), 45, 100, 200).is_none());
    }

    #[test]
    fn rotation_probe_is_bounded_and_does_not_replace_upright_detections() {
        assert!(may_probe_rotations(4000, 2000, false));
        assert!(!may_probe_rotations(4001, 2000, false));
        assert!(!may_probe_rotations(100, 100, true));
        assert!(!may_probe_rotations(0, 100, false));
        let mut region = example_region();
        assert!(orientation_score(&[region.clone()]).is_some());
        region.confidence = 0.89;
        assert!(orientation_score(&[region.clone()]).is_none());
        region.confidence = 0.99;
        region.text = "I".into();
        assert!(orientation_score(&[region]).is_none());
        assert!(orientation_score(&[]).is_none());
    }

    #[test]
    fn old_crop_results_stay_stale_until_successful_reindex() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE ocr_index(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,recognizer_key TEXT,text TEXT,regions_json TEXT,PRIMARY KEY(root,path));
        INSERT INTO ocr_index VALUES('synthetic','image.png',1,'old-detector','old-recognizer','clipped','[]');").unwrap();
        let (detector, recognizer) =
            crate::ai_models::ocr_bundle_keys("detector-pin", "recognizer-pin");
        assert!(detector.contains(crate::ai_models::OCR_POSTPROCESS_REVISION));
        assert!(recognizer.contains(crate::ai_models::OCR_POSTPROCESS_REVISION));
        assert!(
            !index_is_current(&db, "synthetic", "image.png", 1, &detector, &recognizer).unwrap()
        );
        let visible: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM ocr_index WHERE recognizer_key=?1",
                [&recognizer],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(visible, 0);
        assert_eq!(
            db.query_row("SELECT text FROM ocr_index", [], |row| row
                .get::<_, String>(0))
                .unwrap(),
            "clipped"
        );
        store_result(
            &db,
            "synthetic",
            "image.png",
            1,
            &detector,
            &recognizer,
            &[OcrRegion {
                x: 0.0,
                y: 0.0,
                width: 20.0,
                height: 10.0,
                text: "EXIT123".into(),
                confidence: 1.0,
                rotation_degrees: 0,
            }],
        )
        .unwrap();
        assert!(
            index_is_current(&db, "synthetic", "image.png", 1, &detector, &recognizer).unwrap()
        );
        assert_eq!(
            db.query_row(
                "SELECT text FROM ocr_index WHERE recognizer_key=?1",
                [&recognizer],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "EXIT123"
        );
    }

    #[test]
    fn english_dictionary_contract_is_stable() {
        assert_eq!(OCR_CHARS.chars().count(), 95);
        assert_eq!(OCR_CHARS.chars().next(), Some('0'));
        assert_eq!(OCR_CHARS.chars().last(), Some(' '));
    }

    #[test]
    fn recognizer_tensor_has_fixed_shape() {
        let image = RgbImage::from_pixel(100, 40, image::Rgb([255, 255, 255]));
        assert_eq!(
            recognizer_tensor(&image).len(),
            3 * RECOGNIZER_HEIGHT * RECOGNIZER_WIDTH
        );
    }
}
