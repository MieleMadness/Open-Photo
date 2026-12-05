//! Compare the full-image path with bounded overlapping detector tiles.
use super::*;
use crate::ai_quality_tests::QualityFixture;
use serde_json::json;
use std::{collections::HashSet, time::Instant};

fn tile_regions(
    detector: &mut Session,
    recognizer: &mut Session,
    image: &image::DynamicImage,
    divisions: u32,
) -> Result<Vec<OcrRegion>, String> {
    let (width, height) = image.dimensions();
    let mut regions = Vec::new();
    for row in 0..divisions {
        for column in 0..divisions {
            let left = column * width / divisions;
            let top = row * height / divisions;
            let right = (column + 1) * width / divisions;
            let bottom = (row + 1) * height / divisions;
            if left == right || top == bottom {
                continue;
            }
            let overlap_x = (right - left) / 5;
            let overlap_y = (bottom - top) / 5;
            let x = left.saturating_sub(overlap_x);
            let y = top.saturating_sub(overlap_y);
            let tile = image.crop_imm(
                x,
                y,
                (right + overlap_x).min(width) - x,
                (bottom + overlap_y).min(height) - y,
            );
            for (x1, y1, x2, y2) in detect_regions(detector, &tile)? {
                let center_x = x + x1 + (x2 - x1) / 2;
                let center_y = y + y1 + (y2 - y1) / 2;
                if !(left..right).contains(&center_x) || !(top..bottom).contains(&center_y) {
                    continue;
                }
                let crop = tile.crop_imm(x1, y1, x2 - x1, y2 - y1).to_rgb8();
                let (text, confidence) = recognize_region(recognizer, &crop)?;
                if !text.is_empty() {
                    regions.push(OcrRegion {
                        x: (x + x1) as f32,
                        y: (y + y1) as f32,
                        width: (x2 - x1) as f32,
                        height: (y2 - y1) as f32,
                        text,
                        confidence,
                    });
                    if regions.len() == MAX_REGIONS {
                        return Ok(regions);
                    }
                }
            }
        }
    }
    Ok(regions)
}

fn observation(regions: &[OcrRegion], expected: &[String], began: Instant) -> serde_json::Value {
    let words: HashSet<_> = regions
        .iter()
        .flat_map(|region| region.text.split_whitespace())
        .map(|word| {
            word.trim_matches(|c: char| !c.is_ascii_alphanumeric())
                .to_ascii_uppercase()
        })
        .collect();
    let missing: Vec<_> = expected
        .iter()
        .filter(|term| !words.contains(*term))
        .collect();
    json!({"regions": regions, "missing": missing, "micros": began.elapsed().as_micros()})
}

pub(crate) fn tile_quality_report(
    root: &Path,
    fixtures: &[QualityFixture],
) -> Result<serde_json::Value, String> {
    let (mut detector, mut recognizer, detector_key, recognizer_key) = sessions(Some("cpu"))?;
    let mut observations = Vec::new();
    for fixture in fixtures {
        let expected = fixture
            .expected
            .as_deref()
            .ok_or("Missing OCR reference tokens")?;
        let path = root.join(&fixture.file);
        let began = Instant::now();
        let (_, baseline) = process_photo(
            &mut detector,
            &mut recognizer,
            root.to_str().ok_or("Invalid fixture root")?,
            path.to_str().ok_or("Invalid fixture path")?,
        )?;
        let baseline = observation(&baseline, expected, began);
        let image = crate::image_decode::decode(&path)?;
        let mut tiled = Vec::new();
        for divisions in [2, 3] {
            let began = Instant::now();
            let regions = tile_regions(&mut detector, &mut recognizer, &image, divisions)?;
            tiled.push(json!({
                "divisions": divisions,
                "result": observation(&regions, expected, began)
            }));
        }
        observations.push(json!({
            "id": fixture.id, "expected": expected, "baseline": baseline, "tiled": tiled
        }));
    }
    Ok(
        json!({"detectorKey": detector_key, "recognizerKey": recognizer_key,
              "observations": observations}),
    )
}
