//! Native comparison between the first pass and the production recovery policy.
use super::*;
use crate::ai_quality_tests::QualityFixture;
use std::time::Instant;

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
    device: &str,
) -> Result<serde_json::Value, String> {
    let (mut detector, mut embedder, detector_key, embedder_key) = face_sessions(Some(device))?;
    let mut observations = Vec::new();
    for fixture in fixtures {
        let path = root.join(&fixture.file);
        let image = crate::image_decode::decode(&path)?;
        let started = Instant::now();
        let primary = detect_faces_at_size(&mut detector, &image, DETECTOR_SIZE)?;
        let primary_micros = started.elapsed().as_micros();
        let started = Instant::now();
        let higher = detect_faces_at_size(&mut detector, &image, RECOVERY_SIZE)?;
        let higher_micros = started.elapsed().as_micros();

        let mut kept_indices = Vec::new();
        let mut geometry_matches = 0;
        let mut same_keys = 0;
        let mut retained = Vec::new();
        let rgb = image.to_rgb8();
        for (index, face) in primary.iter().enumerate() {
            let matched = best_overlap(face, &higher);
            if confirmed_face(face, &higher) {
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
        let additional_pass = needs_recovery(&primary);
        let available_recovery: Vec<_> = recovery_candidates(&primary, &higher).collect();
        // Match the explicit rescan timer: include decode, detection and
        // embedding, but exclude model loading and database publication.
        let started = Instant::now();
        let (_, records) = process_image(
            &mut detector,
            &mut embedder,
            root.to_str().ok_or("Invalid fixture root")?,
            path.to_str().ok_or("Invalid fixture path")?,
        )?;
        let production_micros = started.elapsed().as_micros();
        let output: Vec<_> = records.into_iter().map(|record| record.detection).collect();
        let recovered = if additional_pass {
            &available_recovery[..available_recovery
                .len()
                .min(MAX_DETECTIONS - retained.len())]
        } else {
            &[]
        };
        assert_eq!(
            serde_json::to_value(&output).unwrap(),
            serde_json::to_value(retained.iter().chain(recovered).collect::<Vec<_>>()).unwrap(),
            "Production detections differ from the probe policy for {}",
            fixture.id
        );
        // The viewer can retry a published zero even if weak first-pass
        // candidates were discarded during confirmation.
        let empty_rescan = if output.is_empty() {
            let started = Instant::now();
            let (_, records) = process_image_checked(
                &mut detector,
                &mut embedder,
                root.to_str().ok_or("Invalid fixture root")?,
                path.to_str().ok_or("Invalid fixture path")?,
                Some(&[]),
                |_| Ok(()),
            )?;
            let elapsed = started.elapsed().as_micros();
            let detail = if needs_recovery(&higher) {
                detect_faces_at_size(&mut detector, &image, RESCAN_DETAIL_SIZE)?
            } else {
                Vec::new()
            };
            let strong: Vec<_> = higher
                .iter()
                .filter(|face| face.score >= RECOVERY_CONFIDENCE)
                .collect();
            let expected: Vec<_> = strong
                .iter()
                .copied()
                .chain(detail.iter().filter(|face| {
                    face.score >= RECOVERY_CONFIDENCE
                        && strong.iter().all(|prior| iou(prior, face) < NMS_THRESHOLD)
                }))
                .take(MAX_DETECTIONS)
                .collect();
            assert_eq!(
                serde_json::to_value(
                    records
                        .iter()
                        .map(|record| &record.detection)
                        .collect::<Vec<_>>()
                )
                .unwrap(),
                serde_json::to_value(&expected).unwrap(),
                "Explicit rescan detections differ for {}",
                fixture.id
            );
            Some((
                records
                    .into_iter()
                    .map(|record| record.detection)
                    .collect::<Vec<_>>(),
                elapsed,
            ))
        } else {
            None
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
        let partial_rescan = if !output.is_empty() && output.len() < MAX_DETECTIONS {
            let started = Instant::now();
            let (_, records) = process_image_checked(
                &mut detector,
                &mut embedder,
                root.to_str().ok_or("Invalid fixture root")?,
                path.to_str().ok_or("Invalid fixture path")?,
                Some(&output),
                |_| Ok(()),
            )?;
            let elapsed = started.elapsed().as_micros();
            let preserved = if records.is_empty() {
                None
            } else {
                Some(super::publication_tests::probe_group_append(
                    root,
                    &path,
                    &embedder_key,
                    &rgb,
                    &mut embedder,
                    &output,
                    &records,
                )?)
            };
            Some(serde_json::json!({
                "added": records.iter().map(|record| &record.detection).collect::<Vec<_>>(),
                "micros": elapsed,
                "reviewedPreserved": preserved,
            }))
        } else {
            None
        };
        observations.push(serde_json::json!({
            "id": fixture.id, "groupRescan": partial_rescan,
            "expectedFaces": fixture.expected_faces.unwrap_or(usize::from(fixture.subject.is_some())),
            "primary": primary,
            "higher": higher,
            "keptPrimaryIndices": kept_indices,
            "additionalPassWouldRun": additional_pass,
            "availableRecovery": available_recovery,
            "recovered": recovered,
            "productionFaces": output.len(),
            "productionMicros": production_micros,
            "emptyRescanFaces": empty_rescan.as_ref().map(|(faces, _)| faces.len()),
            "emptyRescanDetections": empty_rescan.as_ref().map(|(faces, _)| faces),
            "emptyRescanDetailPass": empty_rescan.is_some() && needs_recovery(&higher),
            "emptyRescanMicros": empty_rescan.as_ref().map(|(_, elapsed)| elapsed),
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
        "confirmationSize": RECOVERY_SIZE,
        "rescanDetailSize": RESCAN_DETAIL_SIZE,
        "confirmationBelowScore": RECOVERY_CONFIDENCE,
        "confirmationMinimumIoU": NMS_THRESHOLD,
        "observations": observations
    }))
}
