//! Native comparison only. The production detector still uses its original input size.
use super::*;
use crate::ai_quality_tests::QualityFixture;
use std::time::Instant;

const CONFIRMATION_SIZE: usize = 640;
const CONFIDENCE_REQUIRING_CONFIRMATION: f32 = 0.80;

fn best_overlap<'a>(
    primary: &FaceDetection,
    higher: &'a [FaceDetection],
) -> Option<&'a FaceDetection> {
    higher
        .iter()
        .filter_map(|face| {
            let overlap = iou(primary, face);
            (overlap >= NMS_THRESHOLD).then_some((face, overlap))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(face, _)| face)
}

pub(crate) fn quality_report(
    root: &Path,
    fixtures: &[&QualityFixture],
) -> Result<serde_json::Value, String> {
    let (mut detector, mut embedder, detector_key, embedder_key) = face_sessions(Some("cpu"))?;
    let mut observations = Vec::new();
    for fixture in fixtures {
        let path = root.join(&fixture.file);
        let image = crate::image_decode::decode(&path)?;
        let started = Instant::now();
        let primary = detect_faces(&mut detector, &image)?;
        let primary_micros = started.elapsed().as_micros();
        let started = Instant::now();
        let higher = detect_faces_at_size(&mut detector, &image, CONFIRMATION_SIZE)?;
        let higher_micros = started.elapsed().as_micros();

        let mut kept_indices = Vec::new();
        let mut geometry_matches = 0;
        let mut same_keys = 0;
        let mut retained = Vec::new();
        let rgb = image.to_rgb8();
        for (index, face) in primary.iter().enumerate() {
            let matched = best_overlap(face, &higher);
            if face.score >= CONFIDENCE_REQUIRING_CONFIRMATION || matched.is_some() {
                kept_indices.push(index);
                retained.push(face);
            }
            if let Some(candidate) = matched {
                let original = face_embedding(&mut embedder, &aligned_crop(&rgb, face)?)?;
                let replacement = face_embedding(&mut embedder, &aligned_crop(&rgb, candidate)?)?;
                geometry_matches += 1;
                if face_key(&embedder_key, &encode_f32(&original))
                    == face_key(&embedder_key, &encode_f32(&replacement))
                {
                    same_keys += 1;
                }
            }
        }
        let additional_pass = primary
            .iter()
            .any(|face| face.score < CONFIDENCE_REQUIRING_CONFIRMATION);
        let available_recovery: Vec<_> = higher
            .iter()
            .filter(|candidate| {
                candidate.score >= CONFIDENCE_REQUIRING_CONFIRMATION
                    && !primary
                        .iter()
                        .any(|face| iou(face, candidate) >= NMS_THRESHOLD)
            })
            .collect();
        let recovered = if additional_pass {
            available_recovery.as_slice()
        } else {
            &[]
        };
        let publication = if recovered.is_empty() {
            None
        } else {
            Some(super::publication_tests::probe_reviewed_reindex(
                root,
                &path,
                &embedder_key,
                &rgb,
                &mut embedder,
                &retained,
                recovered,
            )?)
        };
        observations.push(serde_json::json!({
            "id": fixture.id,
            "expectedFaces": fixture.expected_faces.unwrap_or(usize::from(fixture.subject.is_some())),
            "primary": primary,
            "higher": higher,
            "keptPrimaryIndices": kept_indices,
            "additionalPassWouldRun": additional_pass,
            "availableRecovery": available_recovery,
            "recovered": recovered,
            "reviewedReindex": publication,
            "overlappingPrimaryBoxes": geometry_matches,
            "matchingKeyAfterReplacingGeometry": same_keys,
            "primaryMicros": primary_micros,
            "higherMicros": higher_micros,
        }));
    }
    Ok(serde_json::json!({
        "detectorKey": detector_key,
        "embedderKey": embedder_key,
        "primarySize": DETECTOR_SIZE,
        "confirmationSize": CONFIRMATION_SIZE,
        "confirmationBelowScore": CONFIDENCE_REQUIRING_CONFIRMATION,
        "confirmationMinimumIoU": NMS_THRESHOLD,
        "observations": observations
    }))
}
