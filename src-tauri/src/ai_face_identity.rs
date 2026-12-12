//! Preserve exact identity keys across numerical inference differences.
use super::*;

// Allow only roundoff on a single, unchanged crop.
const POSITION_EPSILON: f32 = 0.01; // source pixels
const VECTOR_EPSILON: f32 = 0.0002;
// A subpixel landmark change can round an aligned RGB sample differently.
// Bound the total drift of the normalized 128-vector, including when every
// individual component passes. Only identical boxes get an outlier allowance.
// For unit embeddings, squared distance = 2 * (1 - cosine). Sum the
// differences in f64 to avoid subtracting two nearly equal f32 values.
// Require agreement to one part per million, even for an identical box.
const MAX_DISTANCE_SQUARED: f64 = 2.0e-6;

struct Prior {
    detection: FaceDetection,
    vector: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Refresh {
    pub(super) linked: HashMap<usize, Vec<u8>>,
    pub(super) retained: Vec<FaceRecord>,
}

fn bounds(d: &FaceDetection) -> [f32; 4] {
    [d.x, d.y, d.width, d.height]
}

impl Prior {
    // A named location found by an explicit rescan can be absent from the
    // ordinary detector output. Keep its original evidence, never transfer
    // its name to another box. Unnamed suggestions expire on replacement.
    fn valid_record(&self, embedding: &[f32]) -> bool {
        let d = &self.detection;
        let norm = embedding.iter().map(|x| x * x).sum::<f32>();
        d.x >= 0.
            && d.y >= 0.
            && d.width > 0.
            && d.height > 0.
            && (d.x + d.width).is_finite()
            && (d.y + d.height).is_finite()
            && (FACE_SCORE_THRESHOLD..=1.).contains(&d.score)
            && d.landmarks.iter().all(|v| v.is_finite())
            && (norm - 1.).abs() < 0.001
    }

    fn same_embedding(&self, next: &FaceRecord) -> Result<bool, String> {
        if next.embedding.len() != 128 {
            return Ok(false);
        }
        let face = &next.detection;
        let exact_box = bounds(&self.detection) == bounds(face);
        let close_landmarks = self
            .detection
            .landmarks
            .iter()
            .zip(face.landmarks)
            .all(|(a, b)| (a - b).abs() <= 0.001);
        let limit = if exact_box && close_landmarks {
            2.0 * VECTOR_EPSILON
        } else {
            VECTOR_EPSILON
        };
        let prior = decode_f32(&self.vector)?;
        let mut distance_squared = 0.0;
        for (a, b) in prior.iter().zip(&next.embedding) {
            let delta = (a - b).abs();
            if !delta.is_finite() || delta > limit {
                return Ok(false);
            }
            distance_squared += f64::from(delta).powi(2);
        }
        Ok(distance_squared <= MAX_DISTANCE_SQUARED)
    }

    fn same_location(&self, face: &FaceDetection) -> bool {
        bounds(&self.detection)
            .iter()
            .zip(bounds(face))
            .chain(self.detection.landmarks.iter().zip(face.landmarks))
            .all(|(a, b)| (a - b).abs() <= POSITION_EPSILON)
    }
}

impl FacePublication<'_> {
    // Called inside the publication transaction before replacing any rows.
    // An explicit append keeps all existing rows untouched and skips this.
    pub(super) fn refresh_plan(&self, db: &Connection) -> Result<Refresh, String> {
        let mut plan = Refresh::default();
        if !crate::source_version::matches(db, self.root, self.path, self.version)? {
            return Ok(plan);
        }
        let mut statement = db
            .prepare(
                "SELECT e.x,e.y,e.width,e.height,e.landmarks,e.vector,e.score,e.face_index,s.faces
             FROM face_embeddings e JOIN face_index_state s
             USING(root,path,modified_unix,detector_key,embedder_key)
             WHERE e.root=?1 AND e.path=?2 AND e.modified_unix=?3 AND e.embedder_key=?4
               AND dimensions=128 AND length(vector)=512 AND length(landmarks)=40
             ORDER BY e.face_index LIMIT ?5",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = statement
            .query(params![
                self.root,
                self.path,
                self.modified,
                self.embedder_key,
                MAX_DETECTIONS + 1
            ])
            .map_err(|e| e.to_string())?;
        let mut prior = Vec::new();
        let mut count = 0;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let coordinate = |i: usize| row.get::<_, f32>(i).map_err(|e| e.to_string());
            let landmarks: Vec<u8> = row.get(4).map_err(|e| e.to_string())?;
            if row.get::<_, i64>(7).map_err(|e| e.to_string())? != prior.len() as i64 {
                return Ok(plan);
            }
            count = row.get::<_, i64>(8).map_err(|e| e.to_string())?;
            prior.push(Prior {
                detection: FaceDetection {
                    x: coordinate(0)?,
                    y: coordinate(1)?,
                    width: coordinate(2)?,
                    height: coordinate(3)?,
                    score: coordinate(6)?,
                    landmarks: decode_f32(&landmarks)?
                        .try_into()
                        .map_err(|_| "Invalid saved landmarks")?,
                },
                vector: row.get(5).map_err(|e| e.to_string())?,
            });
        }
        if prior.len() > MAX_DETECTIONS || count != prior.len() as i64 {
            return Ok(plan);
        }
        for (index, next) in self.faces.iter().enumerate() {
            // Require a unique match in both directions, independent of face order.
            let mut candidates = prior.iter().filter(|p| p.same_location(&next.detection));
            let Some(old) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some()
                || self
                    .faces
                    .iter()
                    .filter(|f| old.same_location(&f.detection))
                    .count()
                    != 1
            {
                continue;
            }
            let bytes = encode_f32(&next.embedding);
            if bytes == old.vector || !old.same_embedding(next)? {
                continue;
            }
            // An exact assignment on the incoming vector always takes priority.
            if person_for_face(db, &face_key(self.embedder_key, &old.vector))?.is_some()
                && person_for_face(db, &face_key(self.embedder_key, &bytes))?.is_none()
            {
                plan.linked.insert(index, old.vector.clone());
            }
        }
        for (index, old) in prior.iter().enumerate() {
            if self.faces.len() + plan.retained.len() >= MAX_DETECTIONS {
                break;
            }
            if self
                .faces
                .iter()
                .any(|next| iou(&old.detection, &next.detection) > 0.)
                || prior.iter().enumerate().any(|(i, other)| {
                    i != index
                        && (old.vector == other.vector
                            || iou(&old.detection, &other.detection) >= NMS_THRESHOLD)
                })
                || !person_for_face(db, &face_key(self.embedder_key, &old.vector))?
                    .is_some_and(|(_, name)| !name.trim().is_empty())
            {
                continue;
            }
            let embedding = decode_f32(&old.vector)?;
            if !old.valid_record(&embedding)
                || self.faces.iter().any(|next| {
                    // A near-identical vector at a different position is ambiguous.
                    next.embedding.len() == embedding.len()
                        && next
                            .embedding
                            .iter()
                            .zip(&embedding)
                            .map(|(a, b)| f64::from(a - b).powi(2))
                            .sum::<f64>()
                            <= MAX_DISTANCE_SQUARED
                })
            {
                continue;
            }
            plan.retained.push(FaceRecord {
                detection: old.detection.clone(),
                embedding,
            });
        }
        Ok(plan)
    }
}
