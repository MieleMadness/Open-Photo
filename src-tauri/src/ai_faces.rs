//! Local People indexing built on the pinned YuNet detector and SFace embedder.
//! Original media is read-only; face boxes and embeddings live in local application data.
use crate::ai_runtime::WorkCheckpoint;
use image::{imageops::FilterType, GenericImageView, Rgb, RgbImage};
use ort::session::Session;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::UNIX_EPOCH,
};

const DETECTOR_SIZE: usize = 320;
const RECOVERY_SIZE: usize = 640;
const GROUP_RESCAN_SIZE: usize = 960;
const RESCAN_DETAIL_SIZE: usize = 1600;
const EMBED_SIZE: usize = 112;
const FACE_SCORE_THRESHOLD: f32 = 0.65;
const RECOVERY_CONFIDENCE: f32 = 0.80;
const NMS_THRESHOLD: f32 = 0.30;
const MAX_DETECTIONS: usize = 100;
const PEOPLE_COSINE_THRESHOLD: f32 = 0.42;
const MAX_BATCH: usize = 512;
const MAX_GROUP_FACES: usize = 10_000;

const ARCFACE_TEMPLATE: [[f64; 2]; 5] = [
    [38.2946, 51.6963],
    [73.5318, 51.5014],
    [56.0252, 71.7366],
    [41.5493, 92.3655],
    [70.7299, 92.2041],
];

#[derive(Clone, PartialEq, Serialize)]
pub struct FaceDetection {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) score: f32,
    pub(crate) landmarks: [f32; 10],
}

#[derive(Serialize)]
pub struct FaceIndexResult {
    requested: usize,
    cancelled: usize,
    indexed_images: usize,
    skipped_images: usize,
    failed_images: usize,
    faces: usize,
    existing_faces: usize,
    errors: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoRescan {
    workspace_id: String,
    source_version: String,
    #[serde(default)]
    find_additional: bool,
}

#[derive(Clone, Serialize)]
pub struct PersonFace {
    root: String,
    path: String,
    face_index: usize,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    score: f32,
}

#[derive(Serialize)]
pub struct PersonGroup {
    id: String,
    name: String,
    legacy_id: String,
    members: Vec<PersonFace>,
}

#[derive(Serialize)]
pub struct FaceIndexStatus {
    indexed_images: usize,
    faces: usize,
}

struct FaceRecord {
    detection: FaceDetection,
    embedding: Vec<f32>,
}

#[path = "ai_people_changes.rs"]
pub(crate) mod people_changes;

pub(crate) fn database() -> Result<Connection, String> {
    let directory = dirs::data_local_dir()
        .ok_or("Windows local data directory unavailable")?
        .join("Open-Photo");
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let connection =
        Connection::open(directory.join("ai-faces.sqlite")).map_err(|e| e.to_string())?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    initialize_database(&connection)?;
    Ok(connection)
}

fn initialize_database(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS face_index_state (
                root TEXT NOT NULL,
                path TEXT NOT NULL,
                modified_unix INTEGER NOT NULL,
                detector_key TEXT NOT NULL,
                embedder_key TEXT NOT NULL,
                faces INTEGER NOT NULL,
                PRIMARY KEY(root, path)
            );
            CREATE TABLE IF NOT EXISTS face_embeddings (
                root TEXT NOT NULL,
                path TEXT NOT NULL,
                face_index INTEGER NOT NULL,
                modified_unix INTEGER NOT NULL,
                detector_key TEXT NOT NULL,
                embedder_key TEXT NOT NULL,
                x REAL NOT NULL,
                y REAL NOT NULL,
                width REAL NOT NULL,
                height REAL NOT NULL,
                score REAL NOT NULL,
                landmarks BLOB NOT NULL,
                dimensions INTEGER NOT NULL,
                vector BLOB NOT NULL,
                PRIMARY KEY(root, path, face_index)
            );
            CREATE INDEX IF NOT EXISTS idx_face_embedder
              ON face_embeddings(embedder_key);
            CREATE INDEX IF NOT EXISTS idx_face_state_models
              ON face_index_state(detector_key, embedder_key);",
        )
        .map_err(|e| e.to_string())?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS people (
        id TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT '');
        CREATE TABLE IF NOT EXISTS person_faces (
        face_key TEXT PRIMARY KEY, person_id TEXT NOT NULL REFERENCES people(id));",
        )
        .map_err(|e| e.to_string())?;
    people_changes::initialize(connection)?;
    crate::source_version::initialize(connection)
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

fn encode_f32(values: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn decode_f32(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if !bytes.len().is_multiple_of(4) {
        return Err("Stored face embedding is corrupt".into());
    }
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect())
}

fn normalize(values: &mut [f32]) -> Result<(), String> {
    let norm = values.iter().map(|value| value * value).sum::<f32>().sqrt();
    if norm == 0.0 || !norm.is_finite() {
        return Err("Face embedding has no usable magnitude".into());
    }
    for value in values {
        *value /= norm;
    }
    Ok(())
}

fn cosine_similarity(left: &[f32], right: &[f32]) -> f32 {
    if left.len() != right.len() || left.is_empty() {
        return -1.0;
    }
    left.iter().zip(right).map(|(a, b)| a * b).sum::<f32>()
}

fn face_sessions(device: Option<&str>) -> Result<(Session, Session, String, String), String> {
    face_sessions_checked(device, |_| Ok(()))
}
fn face_sessions_checked(
    device: Option<&str>,
    mut check: impl FnMut(WorkCheckpoint) -> Result<(), String>,
) -> Result<(Session, Session, String, String), String> {
    crate::ai_runtime::normalized_device(device)?;
    check(WorkCheckpoint::ModelVerification)?;
    let (detector_key, embedder_key) = crate::ai_models::validate_supported_face_bundle()?;
    check(WorkCheckpoint::Runtime)?;
    let environment = crate::ai_runtime::environment()?;

    check(WorkCheckpoint::Detector)?;
    let detector_path = crate::ai_models::installed_model_path("faces")?;
    let detector = crate::ai_runtime::load_session(
        &environment,
        device,
        &detector_path,
        "YuNet face detector",
        || check(WorkCheckpoint::Detector),
    )?;

    if detector.inputs().len() != 1 || detector.outputs().len() != 12 {
        return Err("Supported YuNet detector must expose one input and 12 output heads".into());
    }
    let required = [
        "cls_8", "cls_16", "cls_32", "obj_8", "obj_16", "obj_32", "bbox_8", "bbox_16", "bbox_32",
        "kps_8", "kps_16", "kps_32",
    ];
    for name in required {
        if !detector
            .outputs()
            .iter()
            .any(|output| output.name() == name)
        {
            return Err(format!("Supported YuNet output {name} is missing"));
        }
    }

    check(WorkCheckpoint::Secondary)?;
    let embedder_path = crate::ai_models::installed_model_path("face_embedder")?;
    let embedder = crate::ai_runtime::load_session(
        &environment,
        device,
        &embedder_path,
        "SFace embedder",
        || check(WorkCheckpoint::Secondary),
    )?;
    if embedder.inputs().len() != 1 || embedder.outputs().len() != 1 {
        return Err("Supported SFace embedder must expose one input and one output".into());
    }

    check(WorkCheckpoint::Ready)?;
    Ok((detector, embedder, detector_key, embedder_key))
}

fn detector_tensor(image: &image::DynamicImage, size: usize) -> Result<(Vec<f32>, f32), String> {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Err("Cannot detect faces in an empty image".into());
    }

    let scale = (size as f32 / width as f32).min(size as f32 / height as f32);
    let new_width = ((width as f32 * scale).round() as u32).clamp(1, size as u32);
    let new_height = ((height as f32 * scale).round() as u32).clamp(1, size as u32);
    let resized = image
        .resize_exact(new_width, new_height, FilterType::Triangle)
        .to_rgb8();

    let plane = size * size;
    let mut tensor = vec![0.0_f32; plane * 3];
    for y in 0..new_height as usize {
        for x in 0..new_width as usize {
            let pixel = resized.get_pixel(x as u32, y as u32);
            let index = y * size + x;
            tensor[index] = f32::from(pixel[2]);
            tensor[index + plane] = f32::from(pixel[1]);
            tensor[index + plane * 2] = f32::from(pixel[0]);
        }
    }

    Ok((tensor, scale))
}

fn clamp(value: f32, min: f32, max: f32) -> f32 {
    value.max(min).min(max)
}

fn iou(left: &FaceDetection, right: &FaceDetection) -> f32 {
    let left_x2 = left.x + left.width;
    let left_y2 = left.y + left.height;
    let right_x2 = right.x + right.width;
    let right_y2 = right.y + right.height;
    let x1 = left.x.max(right.x);
    let y1 = left.y.max(right.y);
    let x2 = left_x2.min(right_x2);
    let y2 = left_y2.min(right_y2);
    let intersection = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
    let union = left.width * left.height + right.width * right.height - intersection;
    if union <= 0.0 {
        0.0
    } else {
        intersection / union
    }
}

fn non_max_suppression(mut faces: Vec<FaceDetection>) -> Vec<FaceDetection> {
    faces.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut kept: Vec<FaceDetection> = Vec::with_capacity(faces.len().min(100));
    for face in faces {
        if kept
            .iter()
            .any(|existing| iou(existing, &face) >= NMS_THRESHOLD)
        {
            continue;
        }
        kept.push(face);
        if kept.len() >= MAX_DETECTIONS {
            break;
        }
    }
    kept
}

fn detect_faces(
    session: &mut Session,
    image: &image::DynamicImage,
    check: impl FnMut(WorkCheckpoint) -> Result<(), String>,
) -> Result<Vec<FaceDetection>, String> {
    detect_with_recovery(|size| detect_faces_at_size(session, image, size), check)
}

fn needs_recovery(primary: &[FaceDetection]) -> bool {
    primary.iter().any(|face| face.score < RECOVERY_CONFIDENCE)
}

fn confirmed_face(face: &FaceDetection, higher: &[FaceDetection]) -> bool {
    face.score >= RECOVERY_CONFIDENCE
        || higher
            .iter()
            .any(|candidate| iou(face, candidate) >= NMS_THRESHOLD)
}

fn recovery_candidates<'a>(
    primary: &'a [FaceDetection],
    higher: &'a [FaceDetection],
) -> impl Iterator<Item = &'a FaceDetection> {
    higher.iter().filter(move |candidate| {
        candidate.score >= RECOVERY_CONFIDENCE
            && primary
                .iter()
                .all(|face| iou(face, candidate) < NMS_THRESHOLD)
    })
}

fn detect_with_recovery(
    mut detect: impl FnMut(usize) -> Result<Vec<FaceDetection>, String>,
    mut check: impl FnMut(WorkCheckpoint) -> Result<(), String>,
) -> Result<Vec<FaceDetection>, String> {
    let mut primary = detect(DETECTOR_SIZE)?;
    if !needs_recovery(&primary) {
        return Ok(primary);
    }
    check(WorkCheckpoint::DetectionRecovery)?;
    let higher = detect(RECOVERY_SIZE)?;
    let recovered: Vec<_> = recovery_candidates(&primary, &higher).cloned().collect();
    primary.retain(|face| confirmed_face(face, &higher));
    // Retained faces keep their original geometry, landmarks, and relative order.
    primary.extend(recovered.into_iter().take(MAX_DETECTIONS - primary.len()));
    Ok(primary)
}

// Only an explicit retry of a current zero-face result can use the larger tensor.
// Keep the original strong boxes and require full confidence for every addition.
fn detect_empty_rescan(
    mut detect: impl FnMut(usize) -> Result<Vec<FaceDetection>, String>,
    mut check: impl FnMut(WorkCheckpoint) -> Result<(), String>,
) -> Result<Vec<FaceDetection>, String> {
    let mut faces = detect(RECOVERY_SIZE)?;
    let retry = needs_recovery(&faces);
    faces.retain(|face| face.score >= RECOVERY_CONFIDENCE);
    if retry {
        check(WorkCheckpoint::DetectionRecovery)?;
        let detail = detect(RESCAN_DETAIL_SIZE)?;
        let additional: Vec<_> = recovery_candidates(&faces, &detail)
            .take(MAX_DETECTIONS - faces.len())
            .cloned()
            .collect();
        faces.extend(additional);
    }
    Ok(faces)
}

// Existing boxes may already belong to reviewed people. Only propose new,
// high-confidence locations independently visible at both resolutions.
fn detect_additional_faces(
    existing: &[FaceDetection],
    mut detect: impl FnMut(usize) -> Result<Vec<FaceDetection>, String>,
    mut check: impl FnMut(WorkCheckpoint) -> Result<(), String>,
) -> Result<Vec<FaceDetection>, String> {
    let detail = detect(GROUP_RESCAN_SIZE)?;
    let candidates: Vec<_> = recovery_candidates(existing, &detail).collect();
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    check(WorkCheckpoint::DetectionRecovery)?;
    let mut confirmations = detect(RECOVERY_SIZE)?;
    confirmations.retain(|face| existing.iter().all(|old| iou(old, face) < NMS_THRESHOLD));
    Ok(candidates
        .into_iter()
        .filter_map(|face| {
            let index = confirmations
                .iter()
                .position(|other| iou(other, face) >= NMS_THRESHOLD)?;
            confirmations.swap_remove(index);
            Some(face.clone())
        })
        .take(MAX_DETECTIONS.saturating_sub(existing.len()))
        .collect())
}

fn detect_faces_at_size(
    session: &mut Session,
    image: &image::DynamicImage,
    size: usize,
) -> Result<Vec<FaceDetection>, String> {
    let (original_width, original_height) = image.dimensions();
    let (values, scale) = detector_tensor(image, size)?;
    let tensor =
        ort::value::Tensor::from_array(([1usize, 3, size, size], values.into_boxed_slice()))
            .map_err(|e| e.to_string())?;
    let output_names: Vec<String> = session
        .outputs()
        .iter()
        .map(|output| output.name().to_string())
        .collect();
    let outputs = session
        .run(ort::inputs![tensor])
        .map_err(|e| format!("YuNet face detection failed: {e}"))?;
    let read_output = |name: &str| -> Result<Vec<f32>, String> {
        let index = output_names
            .iter()
            .position(|candidate| candidate == name)
            .ok_or_else(|| format!("YuNet output {name} is missing"))?;
        let (_, data) = outputs[index]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("YuNet output {name} is not float32: {e}"))?;
        Ok(data.to_vec())
    };

    let mut detections = Vec::new();
    for stride in [8usize, 16, 32] {
        let cls = read_output(&format!("cls_{stride}"))?;
        let obj = read_output(&format!("obj_{stride}"))?;
        let bbox = read_output(&format!("bbox_{stride}"))?;
        let kps = read_output(&format!("kps_{stride}"))?;
        let feature_width = size / stride;
        let cells = feature_width * feature_width;
        if cls.len() != cells
            || obj.len() != cells
            || bbox.len() != cells * 4
            || kps.len() != cells * 10
        {
            return Err(format!(
                "Unexpected YuNet stride {stride} output dimensions"
            ));
        }

        let stride_f = stride as f32;
        for index in 0..cells {
            let score = (clamp(cls[index], 0.0, 1.0) * clamp(obj[index], 0.0, 1.0)).sqrt();
            if score < FACE_SCORE_THRESHOLD {
                continue;
            }
            let col = (index % feature_width) as f32;
            let row = (index / feature_width) as f32;
            let cx = (col + bbox[index * 4]) * stride_f;
            let cy = (row + bbox[index * 4 + 1]) * stride_f;
            let width = bbox[index * 4 + 2].exp() * stride_f;
            let height = bbox[index * 4 + 3].exp() * stride_f;

            let x1 = clamp((cx - width / 2.0) / scale, 0.0, original_width as f32);
            let y1 = clamp((cy - height / 2.0) / scale, 0.0, original_height as f32);
            let x2 = clamp((cx + width / 2.0) / scale, 0.0, original_width as f32);
            let y2 = clamp((cy + height / 2.0) / scale, 0.0, original_height as f32);
            if x2 <= x1 || y2 <= y1 {
                continue;
            }

            let mut landmarks = [0.0_f32; 10];
            for point in 0..5 {
                landmarks[point * 2] = (kps[index * 10 + point * 2] + col) * stride_f / scale;
                landmarks[point * 2 + 1] =
                    (kps[index * 10 + point * 2 + 1] + row) * stride_f / scale;
            }
            detections.push(FaceDetection {
                x: x1,
                y: y1,
                width: x2 - x1,
                height: y2 - y1,
                score,
                landmarks,
            });
        }
    }

    Ok(non_max_suppression(detections))
}

#[cfg(test)]
#[path = "ai_face_confirmation_tests.rs"]
mod confirmation_tests;
#[cfg(test)]
pub(crate) use confirmation_tests::quality_report as confirmation_quality_report;

type Affine = [f64; 6];

fn similarity_transform(source: &[[f64; 2]; 5]) -> Result<Affine, String> {
    let mut source_mean = [0.0_f64; 2];
    let mut target_mean = [0.0_f64; 2];
    for index in 0..5 {
        source_mean[0] += source[index][0];
        source_mean[1] += source[index][1];
        target_mean[0] += ARCFACE_TEMPLATE[index][0];
        target_mean[1] += ARCFACE_TEMPLATE[index][1];
    }
    source_mean[0] /= 5.0;
    source_mean[1] /= 5.0;
    target_mean[0] /= 5.0;
    target_mean[1] /= 5.0;

    let mut a = 0.0_f64;
    let mut b = 0.0_f64;
    let mut variance = 0.0_f64;
    for index in 0..5 {
        let sx = source[index][0] - source_mean[0];
        let sy = source[index][1] - source_mean[1];
        let dx = ARCFACE_TEMPLATE[index][0] - target_mean[0];
        let dy = ARCFACE_TEMPLATE[index][1] - target_mean[1];
        a += sx * dx + sy * dy;
        b += sx * dy - sy * dx;
        variance += sx * sx + sy * sy;
    }
    if variance <= f64::EPSILON {
        return Err("Face landmarks are coincident".into());
    }
    a /= variance;
    b /= variance;
    Ok([
        a,
        -b,
        target_mean[0] - (a * source_mean[0] - b * source_mean[1]),
        b,
        a,
        target_mean[1] - (b * source_mean[0] + a * source_mean[1]),
    ])
}

fn invert_affine(matrix: Affine) -> Result<Affine, String> {
    let determinant = matrix[0] * matrix[4] - matrix[1] * matrix[3];
    if determinant.abs() <= f64::EPSILON {
        return Err("Face alignment transform is singular".into());
    }
    let inverse = 1.0 / determinant;
    let a = matrix[4] * inverse;
    let b = -matrix[1] * inverse;
    let d = -matrix[3] * inverse;
    let e = matrix[0] * inverse;
    Ok([
        a,
        b,
        -(a * matrix[2] + b * matrix[5]),
        d,
        e,
        -(d * matrix[2] + e * matrix[5]),
    ])
}

fn bilinear_sample(image: &RgbImage, x: f64, y: f64) -> Rgb<u8> {
    let width = image.width() as i32;
    let height = image.height() as i32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - f64::from(x0);
    let fy = y - f64::from(y0);
    let samples = [
        (x0, y0, (1.0 - fx) * (1.0 - fy)),
        (x0 + 1, y0, fx * (1.0 - fy)),
        (x0, y0 + 1, (1.0 - fx) * fy),
        (x0 + 1, y0 + 1, fx * fy),
    ];
    let mut channels = [0.0_f64; 3];
    for (px, py, weight) in samples {
        if px < 0 || py < 0 || px >= width || py >= height || weight <= 0.0 {
            continue;
        }
        let pixel = image.get_pixel(px as u32, py as u32);
        for channel in 0..3 {
            channels[channel] += f64::from(pixel[channel]) * weight;
        }
    }
    Rgb([
        channels[0].round().clamp(0.0, 255.0) as u8,
        channels[1].round().clamp(0.0, 255.0) as u8,
        channels[2].round().clamp(0.0, 255.0) as u8,
    ])
}

fn aligned_crop(image: &RgbImage, detection: &FaceDetection) -> Result<RgbImage, String> {
    let mut source = [[0.0_f64; 2]; 5];
    for (index, point) in source.iter_mut().enumerate() {
        point[0] = f64::from(detection.landmarks[index * 2]);
        point[1] = f64::from(detection.landmarks[index * 2 + 1]);
    }
    let inverse = invert_affine(similarity_transform(&source)?)?;
    let mut output = RgbImage::new(EMBED_SIZE as u32, EMBED_SIZE as u32);
    for y in 0..EMBED_SIZE {
        for x in 0..EMBED_SIZE {
            let source_x = inverse[0] * x as f64 + inverse[1] * y as f64 + inverse[2];
            let source_y = inverse[3] * x as f64 + inverse[4] * y as f64 + inverse[5];
            output.put_pixel(
                x as u32,
                y as u32,
                bilinear_sample(image, source_x, source_y),
            );
        }
    }
    Ok(output)
}

fn face_embedding(session: &mut Session, crop: &RgbImage) -> Result<Vec<f32>, String> {
    let plane = EMBED_SIZE * EMBED_SIZE;
    let mut values = vec![0.0_f32; plane * 3];
    for y in 0..EMBED_SIZE {
        for x in 0..EMBED_SIZE {
            let pixel = crop.get_pixel(x as u32, y as u32);
            let index = y * EMBED_SIZE + x;
            values[index] = f32::from(pixel[0]);
            values[index + plane] = f32::from(pixel[1]);
            values[index + plane * 2] = f32::from(pixel[2]);
        }
    }
    let tensor = ort::value::Tensor::from_array((
        [1usize, 3, EMBED_SIZE, EMBED_SIZE],
        values.into_boxed_slice(),
    ))
    .map_err(|e| e.to_string())?;
    let outputs = session
        .run(ort::inputs![tensor])
        .map_err(|e| format!("SFace embedding inference failed: {e}"))?;
    if outputs.len() != 1 {
        return Err("SFace returned an unexpected output count".into());
    }
    let (_, data) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("SFace output is not float32: {e}"))?;
    if data.len() != 128 {
        return Err(format!(
            "Supported SFace model must return 128 values, got {}",
            data.len()
        ));
    }
    let mut embedding = data.to_vec();
    normalize(&mut embedding)?;
    Ok(embedding)
}

#[cfg(test)]
fn process_image(
    detector: &mut Session,
    embedder: &mut Session,
    root: &str,
    path: &str,
) -> Result<(i64, Vec<FaceRecord>), String> {
    process_image_checked(detector, embedder, root, path, None, |_| Ok(()))
}
fn process_image_checked(
    detector: &mut Session,
    embedder: &mut Session,
    root: &str,
    path: &str,
    rescan: Option<&[FaceDetection]>,
    mut check: impl FnMut(WorkCheckpoint) -> Result<(), String>,
) -> Result<(i64, Vec<FaceRecord>), String> {
    check(WorkCheckpoint::Decode)?;
    let source = crate::safe_media_path(root, path)?;
    let modified = modified_unix(&source)?;
    let image = crate::image_decode::decode(&source)?;
    check(WorkCheckpoint::Detection)?;
    let rgb = image.to_rgb8();
    let detections = match rescan {
        Some([]) => detect_empty_rescan(
            |size| detect_faces_at_size(detector, &image, size),
            &mut check,
        )?,
        Some(existing) => detect_additional_faces(
            existing,
            |size| detect_faces_at_size(detector, &image, size),
            &mut check,
        )?,
        None => detect_faces(detector, &image, &mut check)?,
    };
    check(WorkCheckpoint::DetectionFinished)?;
    let faces = crate::ai_runtime::collect_checked(detections, &mut check, |detection| {
        let crop = aligned_crop(&rgb, &detection)?;
        let embedding = face_embedding(embedder, &crop)?;
        Ok(Some(FaceRecord {
            detection,
            embedding,
        }))
    })?;
    check(WorkCheckpoint::Finished)?;
    Ok((modified, faces))
}

#[cfg(test)]
pub(crate) fn compare_providers(
    cpu: &mut (Session, Session),
    auto: &mut (Session, Session),
    (root, path): (&str, &str),
    check_cancel: bool,
    rescan: bool,
) -> serde_json::Value {
    let run = |(detector, secondary): &mut (Session, Session)| {
        if check_cancel {
            let cancelled = process_image_checked(detector, secondary, root, path, None, |point| {
                if point == WorkCheckpoint::DetectionFinished {
                    Err("cancelled".into())
                } else {
                    Ok(())
                }
            });
            assert_eq!(cancelled.err().as_deref(), Some("cancelled"));
        }
        let start = std::time::Instant::now();
        let (_, mut records) =
            process_image_checked(detector, secondary, root, path, None, |_| Ok(())).unwrap();
        let indexed = records.len();
        let index_micros = start.elapsed().as_micros();
        let details = rescan.then(|| {
            let prior: Vec<_> = records.iter().map(|f| f.detection.clone()).collect();
            let start = std::time::Instant::now();
            let (_, added) =
                process_image_checked(detector, secondary, root, path, Some(&prior), |_| Ok(()))
                    .unwrap();
            let micros = start.elapsed().as_micros();
            records.extend(added);
            let boxes: Vec<_> = records
                .iter()
                .map(|f| {
                    let d = &f.detection;
                    [d.x, d.y, d.width, d.height]
                })
                .collect();
            serde_json::json!({"indexed":indexed, "rescanMicros":micros, "boxes":boxes})
        });
        (index_micros, records, details, indexed)
    };
    let (cpu_micros, a, cpu_details, cpu_indexed) = run(cpu);
    let (auto_micros, b, auto_details, auto_indexed) = run(auto);
    // Reindex into an isolated database with the same embedder and a changed
    // detector key. Normal preference changes alone skip current photos.
    let groups = publication_tests::reindexed_groups(
        Path::new(root),
        Path::new(path),
        "paired-sface",
        &a,
        &b,
    )
    .unwrap();
    let reverse = publication_tests::reindexed_groups(
        Path::new(root),
        Path::new(path),
        "paired-sface",
        &b,
        &a,
    )
    .unwrap();
    // Compare by geometry, never by score order. Keep vectors in memory.
    let mut available: Vec<_> = b.iter().enumerate().collect();
    let mut pairs = Vec::new();
    for (left_index, left) in a.iter().enumerate() {
        let Some((index, overlap)) = available
            .iter()
            .enumerate()
            .map(|(index, (_, right))| (index, iou(&left.detection, &right.detection)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, overlap)| *overlap >= 0.5)
        else {
            continue;
        };
        let (right_index, right) = available.swap_remove(index);
        let delta = left
            .detection
            .landmarks
            .iter()
            .zip(right.detection.landmarks)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0_f32, f32::max);
        let similarity = cosine_similarity(&left.embedding, &right.embedding);
        assert!(similarity.is_finite());
        let preserved = |groups: &[WorkingGroup], before: usize, after: usize| {
            let review = format!("reviewed-{before}");
            groups.iter().any(|group| {
                group.id == review
                    && group.name == review
                    && group.members.len() == 1
                    && group.members[0].face.face_index == after
            })
        };
        let vector_delta = left
            .embedding
            .iter()
            .zip(&right.embedding)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0_f32, f32::max);
        let distance_squared = left
            .embedding
            .iter()
            .zip(&right.embedding)
            .map(|(a, b)| f64::from(a - b).powi(2))
            .sum::<f64>();
        pairs.push(serde_json::json!({"cpuIndex":left_index,"autoIndex":right_index,
            "distanceSquared":distance_squared,
            "iou":overlap,"maxLandmarkDelta":delta,
            "reviewedPreserved":preserved(&groups,left_index,right_index),
            "reversePreserved":preserved(&reverse,right_index,left_index),"maxVectorDelta":vector_delta,
            "cosine":similarity,"sameVectorBytes":encode_f32(&left.embedding)==encode_f32(&right.embedding)}));
    }
    serde_json::json!({"cpuMicros":cpu_micros,"autoMicros":auto_micros,
        "cpuRescan":cpu_details,"autoRescan":auto_details,
        "cpuToAutoRefresh":rescan.then(|| publication_tests::refreshed_boxes(
            Path::new(root),Path::new(path),&a,&b[..auto_indexed])),
        "autoToCpuRefresh":rescan.then(|| publication_tests::refreshed_boxes(
            Path::new(root),Path::new(path),&b,&a[..cpu_indexed])),
        "cpuCount":a.len(),"autoCount":b.len(),"matched":pairs, "cancelChecked":check_cancel})
}

#[cfg(test)]
pub(crate) fn quality_report(
    root: &Path,
    fixtures: &[&crate::ai_quality_tests::QualityFixture],
) -> Result<serde_json::Value, String> {
    let (mut detector, mut embedder, detector_key, embedder_key) = face_sessions(Some("cpu"))?;
    let mut observations = Vec::new();
    let mut embeddings = Vec::new();
    for fixture in fixtures {
        let path = root.join(&fixture.file);
        let (_, faces) = process_image(
            &mut detector,
            &mut embedder,
            root.to_str().unwrap(),
            path.to_str().unwrap(),
        )?;
        observations.push(serde_json::json!({
            "id": fixture.id,
            "faces": faces.len(),
            "expectedFaces": usize::from(fixture.subject.is_some()),
            "detections": faces.iter().map(|face| &face.detection).collect::<Vec<_>>()
        }));
        if let (Some(subject), [face]) = (fixture.subject.as_deref(), faces.as_slice()) {
            embeddings.push((&fixture.id, subject, face.embedding.clone()));
        }
    }
    let mut pairs = Vec::new();
    for (index, (left, left_subject, left_vector)) in embeddings.iter().enumerate() {
        for (right, right_subject, right_vector) in &embeddings[index + 1..] {
            let similarity = cosine_similarity(left_vector, right_vector);
            if !similarity.is_finite() {
                return Err("Nonfinite face similarity".into());
            }
            pairs.push(serde_json::json!({
                "left": left, "right": right, "sameReferenceIdentity": left_subject == right_subject,
                "similarity": similarity, "passesThreshold": similarity >= PEOPLE_COSINE_THRESHOLD
            }));
        }
    }
    Ok(serde_json::json!({
        "detectorKey": detector_key, "embedderKey": embedder_key,
        "threshold": PEOPLE_COSINE_THRESHOLD, "observations": observations, "pairs": pairs
    }))
}

fn current_face_count(
    db: &Connection,
    root: &str,
    path: &str,
    modified: i64,
    detector_key: &str,
    embedder_key: &str,
    version: &str,
) -> Result<Option<usize>, String> {
    if !crate::source_version::matches(db, root, path, version)? {
        return Ok(None);
    }
    db.query_row(
        "SELECT faces FROM face_index_state
            WHERE root=?1 AND path=?2 AND modified_unix=?3
              AND detector_key=?4 AND embedder_key=?5",
        params![root, path, modified, detector_key, embedder_key],
        |row| row.get::<_, usize>(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

// Read only the geometry needed for duplicate suppression. Keep saved vectors
// and their identity links in SQLite throughout the operation.
fn saved_detections(
    db: &Connection,
    root: &str,
    path: &str,
    count: usize,
) -> Result<Vec<FaceDetection>, String> {
    let mut statement = db
        .prepare(
            "SELECT face_index,x,y,width,height,score,landmarks FROM face_embeddings
         WHERE root=?1 AND path=?2 ORDER BY face_index LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;
    let mut rows = statement
        .query(params![root, path, MAX_DETECTIONS + 1])
        .map_err(|e| e.to_string())?;
    let mut faces = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        if row.get::<_, usize>(0).map_err(|e| e.to_string())? != faces.len() {
            return Err("The saved face indices are inconsistent".into());
        }
        let coordinates = |index: usize| row.get::<_, f32>(index).map_err(|e| e.to_string());
        let bytes: Vec<u8> = row.get(6).map_err(|e| e.to_string())?;
        faces.push(FaceDetection {
            x: coordinates(1)?,
            y: coordinates(2)?,
            width: coordinates(3)?,
            height: coordinates(4)?,
            score: coordinates(5)?,
            landmarks: decode_f32(&bytes)?
                .try_into()
                .map_err(|_| "Invalid saved face landmarks")?,
        });
    }
    if faces.len() != count {
        return Err("The saved face count changed. Please retry the scan.".into());
    }
    Ok(faces)
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)] // Publication includes the captured source version.
fn store_faces(
    db: &mut Connection,
    root: &str,
    path: &str,
    modified: i64,
    detector_key: &str,
    embedder_key: &str,
    faces: &[FaceRecord],
    version: &str,
) -> Result<(), String> {
    FacePublication {
        root,
        path,
        modified,
        detector_key,
        embedder_key,
        faces,
        version,
    }
    .stage(db)?
    .commit()
}
#[path = "ai_face_identity.rs"]
mod identity;

struct FacePublication<'a> {
    root: &'a str,
    path: &'a str,
    modified: i64,
    detector_key: &'a str,
    embedder_key: &'a str,
    faces: &'a [FaceRecord],
    version: &'a str,
}
struct PreparedFacePublication<'db> {
    existing_faces: usize,
    transaction: rusqlite::Transaction<'db>,
}
impl PreparedFacePublication<'_> {
    fn commit(self) -> Result<(), String> {
        self.transaction.commit().map_err(|e| e.to_string())
    }
    fn commit_if_current(self, fence: &crate::ai_index::GenerationFence) -> Result<bool, String> {
        fence
            .commit(|| self.commit())
            .map(|result| result.is_some())
    }
}
impl FacePublication<'_> {
    fn stage<'db>(&self, db: &'db mut Connection) -> Result<PreparedFacePublication<'db>, String> {
        // Acquire the writer slot before reading prior identity links.
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        self.stage_in(tx)
    }

    fn stage_rescan<'db>(
        &self,
        db: &'db mut Connection,
        existing: &[FaceDetection],
    ) -> Result<Option<PreparedFacePublication<'db>>, String> {
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        if current_face_count(
            &tx,
            self.root,
            self.path,
            self.modified,
            self.detector_key,
            self.embedder_key,
            self.version,
        )? != Some(existing.len())
            || saved_detections(&tx, self.root, self.path, existing.len())? != existing
        {
            return Ok(None);
        }
        if self.faces.is_empty() {
            crate::source_version::verify(self.root, self.path, self.version)?;
            return Ok(Some(PreparedFacePublication {
                transaction: tx,
                existing_faces: existing.len(),
            }));
        }
        if existing.len() + self.faces.len() > MAX_DETECTIONS {
            return Err("Too many faces in one photo".into());
        }
        self.insert_in(tx, existing.len(), identity::Refresh::default())
            .map(Some)
    }

    fn stage_in<'db>(
        &self,
        transaction: Transaction<'db>,
    ) -> Result<PreparedFacePublication<'db>, String> {
        let plan = self.refresh_plan(&transaction)?;
        transaction
            .execute(
                "DELETE FROM face_embeddings WHERE root=?1 AND path=?2",
                params![self.root, self.path],
            )
            .map_err(|e| e.to_string())?;
        self.insert_in(transaction, 0, plan)
    }

    fn insert_in<'db>(
        &self,
        transaction: Transaction<'db>,
        offset: usize,
        plan: identity::Refresh,
    ) -> Result<PreparedFacePublication<'db>, String> {
        let Self {
            root,
            path,
            modified,
            detector_key,
            embedder_key,
            faces,
            version,
        } = *self;
        let identity::Refresh {
            mut linked,
            retained,
        } = plan;
        let existing_faces = offset + retained.len();
        for (face_index, face) in faces.iter().chain(&retained).enumerate() {
            transaction
                .execute(
                    "INSERT INTO face_embeddings(
                    root,path,face_index,modified_unix,detector_key,embedder_key,
                    x,y,width,height,score,landmarks,dimensions,vector
                 ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
                    params![
                        root,
                        path,
                        (offset + face_index) as i64,
                        modified,
                        detector_key,
                        embedder_key,
                        face.detection.x,
                        face.detection.y,
                        face.detection.width,
                        face.detection.height,
                        face.detection.score,
                        encode_f32(&face.detection.landmarks),
                        face.embedding.len() as i64,
                        linked
                            .remove(&face_index)
                            .unwrap_or_else(|| encode_f32(&face.embedding))
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        transaction
        .execute(
            "INSERT INTO face_index_state(root,path,modified_unix,detector_key,embedder_key,faces)
             VALUES(?1,?2,?3,?4,?5,?6)
             ON CONFLICT(root,path) DO UPDATE SET
               modified_unix=excluded.modified_unix,
               detector_key=excluded.detector_key,
               embedder_key=excluded.embedder_key,
               faces=excluded.faces",
            params![
                root,
                path,
                modified,
                detector_key,
                embedder_key,
                (existing_faces + faces.len()) as i64
            ],
        )
        .map_err(|e| e.to_string())?;
        crate::source_version::publish(&transaction, root, path, version)?;
        Ok(PreparedFacePublication {
            transaction,
            existing_faces,
        })
    }
}
#[cfg(test)]
#[path = "ai_face_publication_tests.rs"]
mod publication_tests;

fn index_batch_blocking(
    root: String,
    paths: Vec<String>,
    device: Option<String>,
    batch: crate::ai_batch::Batch,
    workspace: String,
    rescan: Option<PhotoRescan>,
) -> Result<FaceIndexResult, String> {
    use crate::ai_index::{ManualBatchPolicy, ManualImage};
    let mut result = FaceIndexResult {
        requested: paths.len(),
        cancelled: 0,
        indexed_images: 0,
        skipped_images: 0,
        failed_images: 0,
        faces: 0,
        existing_faces: 0,
        errors: Vec::new(),
    };
    let Some((_residency, startup)) = batch.start() else {
        result.cancelled = result.requested;
        return Ok(result);
    };
    let policy = match ManualBatchPolicy::start(workspace, &root) {
        Ok(policy) => policy,
        Err(error) => {
            result.failed_images = result.requested;
            result.errors.push(error);
            return Ok(result);
        }
    };
    let (mut detector, mut embedder, detector_key, embedder_key) =
        face_sessions(device.as_deref())?;
    let mut db = database()?;
    drop(startup);

    for (index, path) in paths.into_iter().enumerate() {
        let Some(_unit) = batch.unit() else {
            result.cancelled = result.requested - index;
            break;
        };
        let (source, publication) = match policy.image(&root, &path) {
            ManualImage::Allowed(source, publication) => (source, publication),
            ManualImage::Rejected(error) => {
                result.failed_images += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
            ManualImage::Stop(error) => {
                result.failed_images += result.requested - index;
                result.errors.push(error);
                break;
            }
        };
        let modified = match modified_unix(&source) {
            Ok(value) => value,
            Err(error) => {
                result.failed_images += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
        };
        let version = match crate::source_version::capture(&root, &path) {
            Ok(version) => version,
            Err(error) => {
                result.failed_images += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
        };
        if rescan
            .as_ref()
            .is_some_and(|request| request.source_version != version)
        {
            result.failed_images += 1;
            result
                .errors
                .push("Source changed; Sync the library before rescanning for faces".into());
            continue;
        }
        let current = match current_face_count(
            &db,
            &root,
            &path,
            modified,
            &detector_key,
            &embedder_key,
            &version,
        ) {
            Ok(count) => count,
            Err(error) => {
                result.failed_images += 1;
                result.errors.push(format!("{path}: {error}"));
                continue;
            }
        };
        let existing = match (&rescan, current) {
            (None, None) => None,
            (Some(request), Some(count)) if count == 0 || request.find_additional => {
                if count >= MAX_DETECTIONS {
                    result.failed_images += 1;
                    result.errors.push(format!("People already reached the limit of {MAX_DETECTIONS} faces for this photo."));
                    continue;
                }
                match saved_detections(&db, &root, &path, count) {
                    Ok(faces) => Some(faces),
                    Err(error) => {
                        result.failed_images += 1;
                        result.errors.push(error);
                        continue;
                    }
                }
            }
            _ => {
                result.skipped_images += 1;
                continue;
            }
        };

        match process_image_checked(
            &mut detector,
            &mut embedder,
            &root,
            &path,
            existing.as_deref(),
            |_| Ok(()),
        ) {
            Ok((processed_modified, faces)) => {
                let update = FacePublication {
                    root: &root,
                    path: &path,
                    modified: processed_modified,
                    detector_key: &detector_key,
                    embedder_key: &embedder_key,
                    faces: &faces,
                    version: &version,
                };
                let staged = if let Some(prior) = &existing {
                    update.stage_rescan(&mut db, prior)
                } else {
                    update.stage(&mut db).map(Some)
                };
                match staged.and_then(|pending| {
                    pending
                        .map(|prepared| {
                            let _committing =
                                crate::ai_index::commit_slot(&root, &path, &version, || false)?;
                            publication.commit(|| {
                                let count = prepared.existing_faces;
                                prepared.commit()?;
                                Ok(count)
                            })
                        })
                        .transpose()
                }) {
                    Ok(Some(existing_faces)) => {
                        result.indexed_images += 1;
                        result.faces += faces.len();
                        result.existing_faces += existing_faces;
                    }
                    Ok(None) => result.skipped_images += 1,
                    Err(error) => {
                        result.failed_images += 1;
                        result.errors.push(format!("{path}: {error}"));
                    }
                }
            }
            Err(error) => {
                result.failed_images += 1;
                result.errors.push(format!("{path}: {error}"));
            }
        }
    }

    Ok(result)
}

#[tauri::command]
pub async fn ai_index_faces_batch(
    root: String,
    paths: Vec<String>,
    device: Option<String>,
    job_id: Option<String>,
    rescan: Option<PhotoRescan>,
) -> Result<FaceIndexResult, String> {
    crate::ai_runtime::normalized_device(device.as_deref())?;
    let batch = crate::ai_batch::Batch::claim(job_id.as_deref())?;
    let workspace = crate::ai_index::ManualBatchPolicy::capture_workspace(&root, &paths)?;
    if paths.is_empty() || paths.len() > MAX_BATCH {
        return Err(format!(
            "Select between 1 and {MAX_BATCH} photos per People indexing batch"
        ));
    }
    if let Some(request) = &rescan {
        if paths.len() != 1 || request.source_version.is_empty() {
            return Err("Choose one synced photo to rescan for faces".into());
        }
        if request.workspace_id != workspace {
            return Err("The active workspace changed before the rescan".into());
        }
    }
    tauri::async_runtime::spawn_blocking(move || {
        index_batch_blocking(root, paths, device, batch, workspace, rescan)
    })
    .await
    .map_err(|e| format!("People indexing worker failed: {e}"))?
}

#[tauri::command]
pub async fn ai_detect_faces(
    root: String,
    path: String,
    device: Option<String>,
) -> Result<Vec<FaceDetection>, String> {
    crate::ai_runtime::normalized_device(device.as_deref())?;
    crate::ai_work_gate::direct(move || {
        let (mut detector, _, _, _) = face_sessions(device.as_deref())?;
        let source = crate::safe_media_path(&root, &path)?;
        let image = crate::image_decode::decode(&source)?;
        detect_faces(&mut detector, &image, |_| Ok(()))
    })
    .await
}

#[derive(Clone)]
struct GroupCandidate {
    face: PersonFace,
}

#[cfg(test)]
pub(crate) fn bundled_inference_acceptance() -> Result<(), String> {
    let (mut detector, mut embedder, _, _) = face_sessions(Some("cpu"))?;
    let image =
        image::DynamicImage::ImageRgb8(RgbImage::from_pixel(320, 320, image::Rgb([120, 140, 160])));
    let _ = detect_faces(&mut detector, &image, |_| Ok(()))?;
    let crop = RgbImage::from_pixel(
        EMBED_SIZE as u32,
        EMBED_SIZE as u32,
        image::Rgb([120, 140, 160]),
    );
    let values = face_embedding(&mut embedder, &crop)?;
    if values.len() != 128 || values.iter().any(|v| !v.is_finite()) {
        return Err("Bundled SFace inference failed".into());
    }
    Ok(())
}

struct WorkingGroup {
    id: String,
    name: String,
    members: Vec<GroupCandidate>,
    centroid: Vec<f32>,
}

fn unambiguous_unnamed_group(
    groups: &[WorkingGroup],
    vector: &[f32],
    identities: &people_changes::Identities,
) -> Option<usize> {
    let mut candidates = groups
        .iter()
        .enumerate()
        .filter(|(_, group)| cosine_similarity(vector, &group.centroid) >= PEOPLE_COSINE_THRESHOLD);
    let (index, group) = candidates.next()?;
    // A reviewed match still makes another candidate ambiguous, even though
    // automatic grouping is never allowed to attach a face to a named group.
    // That includes a group the user merged into a named person. Groups merged
    // together are one candidate.
    let (kept, name) = identities.kept(&group.id, &group.name);
    if group.name.is_empty()
        && name.is_empty()
        && candidates.all(|(_, other)| {
            other.name.is_empty() && identities.kept(&other.id, &other.name).0 == kept
        })
    {
        Some(index)
    } else {
        None
    }
}

fn stable_group_id(group: &WorkingGroup) -> String {
    let first = &group.members[0].face;
    let mut hash = Sha256::new();
    hash.update(first.root.as_bytes());
    hash.update([0]);
    hash.update(first.path.as_bytes());
    hash.update([0]);
    hash.update(first.face_index.to_le_bytes());
    let digest = format!("{:x}", hash.finalize());
    format!("person-{}", &digest[..12])
}

pub(crate) fn face_key(model: &str, vector: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(model.as_bytes());
    hash.update([0]);
    hash.update(vector);
    format!("{:x}", hash.finalize())
}

fn person_for_face(db: &Connection, key: &str) -> Result<Option<(String, String)>, String> {
    db.query_row("SELECT p.id,p.name FROM people p JOIN person_faces f ON p.id=f.person_id WHERE f.face_key=?1",[key],|row| Ok((row.get(0)?,row.get(1)?)))
        .optional().map_err(|e|e.to_string())
}

#[tauri::command]
pub fn ai_name_person(id: String, name: String) -> Result<(), String> {
    if name.len() > 200 || name.chars().any(char::is_control) {
        return Err("Use a person name of up to 200 characters".into());
    }
    let db = database()?;
    if db
        .execute(
            "UPDATE people SET name=?2 WHERE id=?1",
            params![id, name.trim()],
        )
        .map_err(|e| e.to_string())?
        != 1
    {
        return Err("Person no longer available; refresh People".into());
    }
    Ok(())
}

#[tauri::command]
pub fn ai_people_groups(
    roots: Vec<String>,
    legacy_names: Option<HashMap<String, String>>,
    workspace_id: Option<String>,
) -> Result<Vec<PersonGroup>, String> {
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    let (excluded, publication) = crate::ai_index::people_scope(workspace_id.as_deref(), &roots)?;
    let (_, embedder_key) = crate::ai_models::validate_supported_face_bundle()?;
    let mut db = database()?;
    crate::search_providers::attach_current(&db, &crate::index::current_database_path()?)?;
    crate::search_providers::prepare_scope(&db, &excluded)?;
    let workspace = match workspace_id {
        Some(workspace) => workspace,
        None => {
            crate::user_data::setting("openphoto.activeWorkspace")?.ok_or("Choose a workspace")?
        }
    };
    let identities = people_changes::Identities::load(&db, &workspace)?;
    let (tx, groups) = stage_people_groups(
        &mut db,
        &embedder_key,
        &roots,
        legacy_names,
        &excluded,
        &identities,
    )?;
    // New faces are saved to the original people, so an undo returns each one to its own person.
    let mut groups = identities.present(groups);
    publication.commit(|| tx.commit().map_err(|e| e.to_string()))?;
    groups.sort_by_key(|group| std::cmp::Reverse(group.members.len()));
    Ok(groups)
}

/// Names given to the people in one photo. Reads saved results and starts no recognition.
#[tauri::command]
pub async fn ai_photo_people(
    root: String,
    path: String,
    workspace_id: String,
) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = [root];
        let (excluded, scope) = crate::ai_index::people_scope(Some(&workspace_id), &roots)?;
        let canonical = crate::safe_media_path(&roots[0], &path)?;
        if !crate::ai_index::allows_source(&path, &canonical, &excluded) {
            return Ok(Vec::new());
        }
        let db = database()?;
        crate::search_providers::attach_current(&db, &crate::index::current_database_path()?)?;
        let names = named_people(
            &db,
            &people_changes::Identities::load(&db, &workspace_id)?,
            &crate::ai_models::face_embedder_key(),
            &roots[0],
            &path,
        )?;
        scope.commit(|| Ok(names))
    })
    .await
    .map_err(|e| format!("People lookup failed: {e}"))?
}

fn named_people(
    db: &Connection,
    identities: &people_changes::Identities,
    embedder_key: &str,
    root: &str,
    path: &str,
) -> Result<Vec<String>, String> {
    let mut statement = db
        .prepare(
            "SELECT f.vector FROM face_embeddings f JOIN current_media.media m ON m.root=f.root AND m.path=f.path AND m.modified_unix=f.modified_unix JOIN ai_source_versions sv ON sv.root=f.root AND sv.path=f.path AND sv.version=m.source_version
            WHERE f.embedder_key=?1 AND f.root=?2 AND f.path=?3 ORDER BY f.face_index",
        )
        .map_err(|e| e.to_string())?;
    let mut rows = statement
        .query(params![embedder_key, root, path])
        .map_err(|e| e.to_string())?;
    let mut names: Vec<String> = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let vector = row.get_ref(0).map_err(|e| e.to_string())?;
        let key = face_key(embedder_key, vector.as_blob().map_err(|e| e.to_string())?);
        if let Some((id, name)) = person_for_face(db, &key)? {
            let Some((_, name)) = identities.shown(&id, &name) else {
                continue;
            };
            let name = name.trim();
            if !name.is_empty() && !names.iter().any(|known| known == name) {
                names.push(name.into());
            }
        }
    }
    Ok(names)
}

fn stage_people_groups<'db>(
    db: &'db mut Connection,
    embedder_key: &str,
    roots: &[String],
    legacy_names: Option<HashMap<String, String>>,
    excluded: &[String],
    identities: &people_changes::Identities,
) -> Result<(rusqlite::Transaction<'db>, Vec<WorkingGroup>), String> {
    let tx = db.transaction().map_err(|e| e.to_string())?;
    // Filter roots before applying the cap, so other workspaces cannot crowd this one out.
    let candidates = {
        let mut statement = tx
            .prepare(
                "SELECT f.root,f.path,face_index,x,y,width,height,score,vector FROM face_embeddings f JOIN visible_media m ON m.root=f.root AND m.path=f.path AND m.modified_unix=f.modified_unix JOIN ai_source_versions sv ON sv.root=f.root AND sv.path=f.path AND sv.version=m.source_version
            WHERE embedder_key=?1 AND f.root IN (SELECT value FROM json_each(?2))
            ORDER BY f.root,f.path,face_index LIMIT ?3",
            )
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map(
                params![
                    embedder_key,
                    serde_json::to_string(roots).map_err(|e| e.to_string())?,
                    MAX_GROUP_FACES as i64 + 1
                ],
                |row| {
                    Ok((
                        PersonFace {
                            root: row.get(0)?,
                            path: row.get(1)?,
                            face_index: row.get::<_, i64>(2)? as usize,
                            x: row.get(3)?,
                            y: row.get(4)?,
                            width: row.get(5)?,
                            height: row.get(6)?,
                            score: row.get(7)?,
                        },
                        row.get::<_, Vec<u8>>(8)?,
                    ))
                },
            )
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    if candidates.len() > MAX_GROUP_FACES {
        return Err("People grouping currently supports up to 10,000 faces per workspace; choose fewer folders".into());
    }
    let mut groups: Vec<WorkingGroup> = Vec::new();
    for (face, blob) in candidates {
        let Ok(canonical) = crate::safe_media_path(&face.root, &face.path) else {
            continue;
        };
        if !crate::ai_index::allows_source(&face.path, &canonical, excluded) {
            continue;
        }
        let vector = decode_f32(&blob)?;
        if vector.len() != 128 {
            continue;
        }
        let key = face_key(embedder_key, &blob);
        let prior = person_for_face(&tx, &key)?;
        let target = if let Some((id, _)) = &prior {
            groups.iter().position(|group| &group.id == id)
        } else {
            unambiguous_unnamed_group(&groups, &vector, identities)
        };
        let index = if let Some(index) = target {
            index
        } else {
            let (id, name) = if let Some(prior) = prior {
                prior
            } else {
                let id: String = tx
                    .query_row(
                        "SELECT 'person-' || lower(hex(randomblob(16)))",
                        [],
                        |row| row.get(0),
                    )
                    .map_err(|e| e.to_string())?;
                tx.execute("INSERT INTO people(id) VALUES(?1)", [&id])
                    .map_err(|e| e.to_string())?;
                (id, String::new())
            };
            groups.push(WorkingGroup {
                id,
                name,
                members: Vec::new(),
                centroid: vector.clone(),
            });
            groups.len() - 1
        };
        let group = &mut groups[index];
        tx.execute(
            "INSERT OR IGNORE INTO person_faces(face_key,person_id) VALUES(?1,?2)",
            params![key, group.id],
        )
        .map_err(|e| e.to_string())?;
        let count = group.members.len() as f32;
        for (centroid, value) in group.centroid.iter_mut().zip(&vector) {
            *centroid = (*centroid * count + *value) / (count + 1.0);
        }
        normalize(&mut group.centroid)?;
        group.members.push(GroupCandidate { face });
    }
    let legacy = legacy_names.unwrap_or_default();
    for group in &mut groups {
        if group.name.is_empty() {
            if let Some(name) = legacy
                .get(&stable_group_id(group))
                .filter(|name| name.len() <= 200)
            {
                group.name = name.clone();
                tx.execute(
                    "UPDATE people SET name=?2 WHERE id=?1",
                    params![group.id, group.name],
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok((tx, groups))
}

#[tauri::command]
pub fn ai_face_index_status(roots: Vec<String>) -> Result<FaceIndexStatus, String> {
    if roots.is_empty() {
        return Ok(FaceIndexStatus {
            indexed_images: 0,
            faces: 0,
        });
    }
    let (detector_key, embedder_key) = crate::ai_models::validate_supported_face_bundle()?;
    let allowed: HashSet<String> = roots.into_iter().collect();
    let db = database()?;
    crate::search_providers::attach_current(&db, &crate::index::current_database_path()?)?;
    let excluded = crate::ai_index::active_exclusions()?;
    crate::search_providers::prepare_scope(&db, &excluded)?;
    face_index_status_from(&db, &allowed, &detector_key, &embedder_key)
}

fn face_index_status_from(
    db: &Connection,
    allowed: &HashSet<String>,
    detector_key: &str,
    embedder_key: &str,
) -> Result<FaceIndexStatus, String> {
    let mut statement = db
        .prepare(
            "SELECT f.root,f.faces FROM face_index_state f
             JOIN visible_media m ON m.root=f.root AND m.path=f.path AND m.modified_unix=f.modified_unix
             JOIN ai_source_versions sv ON sv.root=f.root AND sv.path=f.path AND sv.version=m.source_version
             WHERE f.detector_key=?1 AND f.embedder_key=?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map(params![detector_key, embedder_key], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut indexed_images = 0usize;
    let mut faces = 0usize;
    for row in rows {
        let (root, face_count) = row.map_err(|e| e.to_string())?;
        if allowed.contains(&root) {
            indexed_images += 1;
            faces += face_count.max(0) as usize;
        }
    }
    Ok(FaceIndexStatus {
        indexed_images,
        faces,
    })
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
            face_sessions_checked(Some(device), |_| fence.inference_checkpoint())?;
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
        if current_face_count(
            &self.db,
            root,
            path,
            modified,
            &self.first_key,
            &self.second_key,
            &version,
        )?
        .is_some()
        {
            return Ok(true);
        }
        let (processed, records) =
            process_image_checked(&mut self.first, &mut self.second, root, path, None, |_| {
                fence.inference_checkpoint()
            })?;
        if fence.cancelled() {
            return Ok(false);
        }
        crate::ai_index::verify_source(root, path, modified, bytes)?;
        if processed != modified {
            return Err("The source changed during indexing; Sync the library again".into());
        }
        let prepared = FacePublication {
            root,
            path,
            modified,
            detector_key: &self.first_key,
            embedder_key: &self.second_key,
            faces: &records,
            version: &version,
        }
        .stage(&mut self.db)?;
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
    fn candidate(x: f32, score: f32) -> FaceDetection {
        FaceDetection {
            x,
            y: 0.,
            width: 20.,
            height: 20.,
            score,
            landmarks: [x; 10],
        }
    }

    #[test]
    fn weak_box_recovery_is_bounded_and_preserves_primary_geometry() {
        for primary in [vec![], vec![candidate(0., 0.8)]] {
            let size = primary.len();
            let faces = detect_with_recovery(
                |pass| {
                    assert_eq!(pass, DETECTOR_SIZE);
                    Ok(primary.clone())
                },
                |_| panic!("Recovery must not run for empty or strong results"),
            )
            .unwrap();
            assert_eq!(faces.len(), size);
        }
        let primary = [candidate(0., 0.9), candidate(40., 0.7), candidate(80., 0.7)];
        let higher = [
            candidate(41., 0.9),
            candidate(120., 0.8),
            candidate(160., 0.79),
        ];
        let mut passes = Vec::new();
        let result = detect_with_recovery(
            |size| {
                passes.push(size);
                Ok(if size == DETECTOR_SIZE {
                    primary.to_vec()
                } else {
                    higher.to_vec()
                })
            },
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(passes, [DETECTOR_SIZE, RECOVERY_SIZE]);
        assert_eq!(
            result.iter().map(|face| face.x).collect::<Vec<_>>(),
            [0., 40., 120.]
        );
        assert_eq!(result[1].landmarks, primary[1].landmarks);

        let previous = vec![candidate(0., 0.9); MAX_DETECTIONS - 1];
        let mut full = previous.clone();
        full.push(candidate(20., 0.7));
        let result = detect_with_recovery(
            |size| {
                Ok(if size == DETECTOR_SIZE {
                    full.clone()
                } else {
                    vec![candidate(20., 0.9), candidate(50., 0.88)]
                })
            },
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(result.len(), MAX_DETECTIONS);
        assert_eq!(result.last().unwrap().score, 0.7);
    }

    #[test]
    fn explicit_rescan_only_escalates_uncertain_results_and_keeps_strong_boxes() {
        for first in [vec![], vec![candidate(0., 0.8)]] {
            let result = detect_empty_rescan(
                |size| {
                    assert_eq!(size, RECOVERY_SIZE);
                    Ok(first.clone())
                },
                |_| panic!("Unexpected second pass"),
            )
            .unwrap();
            assert_eq!(result.len(), first.len());
        }
        let mut passes = Vec::new();
        let result = detect_empty_rescan(
            |size| {
                passes.push(size);
                Ok(if size == RECOVERY_SIZE {
                    vec![candidate(0., 0.82), candidate(40., 0.71)]
                } else {
                    vec![
                        candidate(1., 0.95),
                        candidate(41., 0.90),
                        candidate(80., 0.80),
                        candidate(120., 0.79),
                    ]
                })
            },
            |point| {
                assert_eq!(point, WorkCheckpoint::DetectionRecovery);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(passes, [640, 1600]);
        assert_eq!(
            result.iter().map(|face| face.x).collect::<Vec<_>>(),
            [0., 41., 80.]
        );
        assert_eq!(result[0].landmarks, [0.; 10]);
        assert_eq!(result[1].landmarks, [41.; 10]);
    }

    #[test]
    fn explicit_rescan_honors_cancellation_and_combined_face_limit() {
        let error = detect_empty_rescan(
            |size| {
                assert_eq!(size, RECOVERY_SIZE);
                Ok(vec![candidate(0., 0.7)])
            },
            |_| Err("cancelled".into()),
        )
        .err()
        .unwrap();
        assert_eq!(error, "cancelled");

        let result = detect_empty_rescan(
            |size| {
                if size == RECOVERY_SIZE {
                    let mut first: Vec<_> = (0..MAX_DETECTIONS - 1)
                        .map(|n| candidate(40. * n as f32, 0.9))
                        .collect();
                    first.push(candidate(4000., 0.7));
                    Ok(first)
                } else {
                    Ok(vec![candidate(4000., 0.95), candidate(4040., 0.9)])
                }
            },
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(result.len(), MAX_DETECTIONS);
        assert_eq!(result.last().unwrap().x, 4000.);
    }

    #[test]
    fn group_rescan_requires_distinct_confirmed_additions() {
        let old = [candidate(0., 0.9)];
        let result = detect_additional_faces(
            &old,
            |size| {
                Ok(if size == GROUP_RESCAN_SIZE {
                    vec![
                        candidate(1., 0.95),
                        candidate(40., 0.90),
                        candidate(80., 0.79),
                        candidate(120., 0.85),
                    ]
                } else {
                    assert_eq!(size, RECOVERY_SIZE);
                    vec![
                        candidate(0., 0.93),
                        candidate(41., 0.71),
                        candidate(80., 0.85),
                    ]
                })
            },
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].x, 40.);
        let none = detect_additional_faces(
            &old,
            |size| {
                assert_eq!(size, GROUP_RESCAN_SIZE);
                Ok(vec![candidate(1., 0.95)])
            },
            |_| panic!("no new locations to confirm"),
        )
        .unwrap();
        assert!(none.is_empty());
        let cancelled = detect_additional_faces(
            &old,
            |size| {
                assert_eq!(size, GROUP_RESCAN_SIZE);
                Ok(vec![candidate(40., 0.95)])
            },
            |_| Err("cancelled".into()),
        )
        .err()
        .unwrap();
        assert_eq!(cancelled, "cancelled");
    }

    #[test]
    fn cancelled_recovery_stops_before_the_second_detector_pass() {
        let error = detect_with_recovery(
            |size| {
                assert_eq!(size, DETECTOR_SIZE);
                Ok(vec![candidate(0., 0.7)])
            },
            |checkpoint| {
                assert_eq!(checkpoint, WorkCheckpoint::DetectionRecovery);
                Err("cancelled".into())
            },
        )
        .err()
        .unwrap();
        assert_eq!(error, "cancelled");
    }
    #[test]
    fn status_counts_only_current_visible_face_results() {
        let db = Connection::open_in_memory().unwrap();
        initialize_database(&db).unwrap();
        db.execute_batch(
            "ATTACH ':memory:' AS current_media;
             CREATE TABLE current_media.media(root TEXT,path TEXT,modified_unix INTEGER,source_version TEXT);
             INSERT INTO current_media.media VALUES
                ('r','r/current',10,'v2'),('r','r/stale',10,'v2'),('r','r/missing',10,'v2'),
                ('r','r/empty',10,'v2'),('r','r/excluded/file',10,'v2'),('other','other/file',10,'v2');
             INSERT INTO face_index_state VALUES
                ('r','r/current',10,'d','e',2),('r','r/stale',10,'d','e',3),
                ('r','r/missing',10,'d','e',4),('r','r/empty',10,'d','e',0),
                ('r','r/excluded/file',10,'d','e',5),('other','other/file',10,'d','e',6);
             INSERT INTO ai_source_versions(root,path,version) VALUES
                ('r','r/current','v2'),('r','r/stale','v1'),('r','r/empty','v2'),
                ('r','r/excluded/file','v2'),('other','other/file','v2');",
        )
        .unwrap();
        crate::search_providers::prepare_scope(&db, &["r/excluded".into()]).unwrap();
        let roots = HashSet::from(["r".into()]);
        let status = face_index_status_from(&db, &roots, "d", "e").unwrap();
        assert_eq!((status.indexed_images, status.faces), (2, 2));
        db.execute(
            "UPDATE ai_source_versions SET version='v2' WHERE path='r/stale'",
            [],
        )
        .unwrap();
        let status = face_index_status_from(&db, &roots, "d", "e").unwrap();
        assert_eq!((status.indexed_images, status.faces), (3, 5));
        let status = face_index_status_from(&db, &roots, "d", "old").unwrap();
        assert_eq!((status.indexed_images, status.faces), (0, 0));
    }

    #[test]
    fn a_photo_lists_only_its_own_current_named_people() {
        let db = Connection::open_in_memory().unwrap();
        initialize_database(&db).unwrap();
        db.execute_batch(
            "ATTACH ':memory:' AS current_media;
             CREATE TABLE current_media.media(root TEXT,path TEXT,modified_unix INTEGER,source_version TEXT);
             INSERT INTO current_media.media VALUES
                ('r','r/a',10,'v2'),('r','r/b',10,'v2'),('r','r/stale',10,'v2'),('r','r/edited',11,'v2');
             INSERT INTO ai_source_versions(root,path,version) VALUES
                ('r','r/a','v2'),('r','r/b','v2'),('r','r/stale','v1'),('r','r/edited','v2');
             INSERT INTO people(id,name) VALUES('1','Ann'),('2',' Ben '),('3','');",
        )
        .unwrap();
        let face = |path: &str, index: i64, value: f32, person: &str| {
            let vector = encode_f32(&[value; 128]);
            db.execute(
                "INSERT INTO face_embeddings(root,path,face_index,modified_unix,detector_key,embedder_key,x,y,width,height,score,landmarks,dimensions,vector) VALUES('r',?1,?2,10,'d','e',0,0,1,1,1,x'',128,?3)",
                params![path, index, vector],
            )
            .unwrap();
            db.execute(
                "INSERT OR IGNORE INTO person_faces(face_key,person_id) VALUES(?1,?2)",
                params![face_key("e", &vector), person],
            )
            .unwrap();
        };
        face("r/a", 0, 2.0, "2");
        face("r/a", 1, 1.0, "1");
        face("r/a", 2, 3.0, "3");
        face("r/a", 3, 4.0, "1");
        face("r/b", 0, 5.0, "1");
        face("r/stale", 0, 6.0, "1");
        face("r/edited", 0, 7.0, "1");
        let unchanged = people_changes::Identities::default();
        let names = |path: &str| named_people(&db, &unchanged, "e", "r", path).unwrap();
        assert_eq!(names("r/a"), ["Ben", "Ann"]);
        assert_eq!(names("r/b"), ["Ann"]);
        // Results for an earlier version of the file no longer describe it.
        assert!(names("r/stale").is_empty());
        assert!(names("r/edited").is_empty());
        assert!(names("r/missing").is_empty());
        assert!(named_people(&db, &unchanged, "other", "r", "r/a")
            .unwrap()
            .is_empty());
        assert!(named_people(&db, &unchanged, "e", "other", "r/a")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn cancelled_people_construction_stops_before_model_or_database_access() {
        let (fence, invalidate) = crate::ai_index::test_generation_fence();
        invalidate();
        assert_eq!(
            IndexWorker::new("cpu", &fence).err().unwrap(),
            "AI indexing generation cancelled"
        );
        assert!(
            face_sessions_checked(Some("cuda"), |_| panic!("invalid device"))
                .err()
                .unwrap()
                .contains("preference")
        );
    }
    #[test]
    #[ignore = "prepared local People models; generated PNG only"]
    fn checked_people_model_and_detection_cancellation_acceptance() {
        crate::ai_models::configure_bundled_directory(
            std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY")
                .expect("staged bundle")
                .into(),
        );
        let mut loading = Vec::new();
        let error = face_sessions_checked(Some("cpu"), |point| {
            loading.push(point);
            if point == WorkCheckpoint::Secondary {
                Err("cancel embedder loading".into())
            } else {
                Ok(())
            }
        })
        .err()
        .unwrap();
        assert_eq!(error, "cancel embedder loading");
        assert!(!loading.contains(&WorkCheckpoint::Ready));
        let (mut first, mut second, _, _) = face_sessions(Some("cpu")).unwrap();
        let folder = std::env::temp_dir().join(format!(
            "openphoto-people-checkpoints-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir(&folder).unwrap();
        let file = folder.join("synthetic.png");
        RgbImage::from_pixel(320, 192, Rgb([240, 240, 240]))
            .save(&file)
            .unwrap();
        let before = std::fs::read(&file).unwrap();
        let (fence, invalidate) = crate::ai_index::test_generation_fence();
        let mut points = Vec::new();
        let error = process_image_checked(
            &mut first,
            &mut second,
            folder.to_str().unwrap(),
            file.to_str().unwrap(),
            None,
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
        process_image(
            &mut first,
            &mut second,
            folder.to_str().unwrap(),
            file.to_str().unwrap(),
        )
        .unwrap();
        let vector = face_embedding(
            &mut second,
            &RgbImage::from_pixel(112, 112, Rgb([240, 240, 240])),
        )
        .unwrap();
        assert_eq!(vector.len(), 128);
        assert!(vector.iter().all(|v| v.is_finite()));
        assert_eq!(std::fs::read(&file).unwrap(), before);
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn reviewed_person_identity_is_independent_of_filename_or_first_member() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE people(id TEXT PRIMARY KEY,name TEXT);
          CREATE TABLE person_faces(face_key TEXT PRIMARY KEY,person_id TEXT);
          INSERT INTO people VALUES('immutable-id','Alex');",
        )
        .unwrap();
        let key = face_key("model", &[1, 2, 3]);
        db.execute("INSERT INTO person_faces VALUES(?1,'immutable-id')", [&key])
            .unwrap();
        // File/root names and group order are deliberately absent from the identity key.
        assert_eq!(
            person_for_face(&db, &face_key("model", &[1, 2, 3])).unwrap(),
            Some(("immutable-id".into(), "Alex".into()))
        );
        assert!(person_for_face(&db, &face_key("other-model", &[1, 2, 3]))
            .unwrap()
            .is_none());
    }

    #[test]
    fn cosine_similarity_prefers_identical_face_vectors() {
        assert!(
            cosine_similarity(&[1.0, 0.0], &[1.0, 0.0])
                > cosine_similarity(&[1.0, 0.0], &[0.0, 1.0])
        );
    }

    #[test]
    fn non_max_suppression_removes_overlapping_lower_score_face() {
        let landmarks = [0.0; 10];
        let result = non_max_suppression(vec![
            FaceDetection {
                x: 10.0,
                y: 10.0,
                width: 100.0,
                height: 100.0,
                score: 0.9,
                landmarks,
            },
            FaceDetection {
                x: 12.0,
                y: 12.0,
                width: 98.0,
                height: 98.0,
                score: 0.8,
                landmarks,
            },
        ]);
        assert_eq!(result.len(), 1);
        assert!((result[0].score - 0.9).abs() < 0.001);
    }

    #[test]
    fn arcface_template_fits_itself() {
        let transform = similarity_transform(&ARCFACE_TEMPLATE).unwrap();
        assert!((transform[0] - 1.0).abs() < 0.0001);
        assert!(transform[1].abs() < 0.0001);
        assert!(transform[2].abs() < 0.0001);
    }
}
