//! Preserve exact identity keys across numerical inference differences.
use super::*;

// Allow only roundoff on a single, unchanged crop.
const POSITION_EPSILON: f32 = 0.01; // source pixels
const VECTOR_EPSILON: f32 = 0.0002;

struct Prior {
    bounds: [f32; 4],
    landmarks: Vec<f32>,
    vector: Vec<u8>,
}

impl Prior {
    fn same_location(&self, face: &FaceDetection) -> bool {
        let bounds = [face.x, face.y, face.width, face.height];
        self.bounds
            .iter()
            .zip(bounds)
            .chain(self.landmarks.iter().zip(face.landmarks))
            .all(|(a, b)| (a - b).abs() <= POSITION_EPSILON)
    }
}

impl FacePublication<'_> {
    // Called inside the publication transaction before replacing any rows.
    // An explicit append keeps all existing rows untouched and skips this.
    pub(super) fn linked_vectors(
        &self,
        db: &Connection,
    ) -> Result<HashMap<usize, Vec<u8>>, String> {
        let mut linked = HashMap::new();
        if self.faces.is_empty()
            || !crate::source_version::matches(db, self.root, self.path, self.version)?
        {
            return Ok(linked);
        }
        let mut statement = db
            .prepare(
                "SELECT x,y,width,height,landmarks,vector FROM face_embeddings
             WHERE root=?1 AND path=?2 AND modified_unix=?3 AND embedder_key=?4
               AND dimensions=128 AND length(vector)=512 AND length(landmarks)=40
             LIMIT ?5",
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
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let coordinate = |i: usize| row.get::<_, f32>(i).map_err(|e| e.to_string());
            let landmarks: Vec<u8> = row.get(4).map_err(|e| e.to_string())?;
            prior.push(Prior {
                bounds: [
                    coordinate(0)?,
                    coordinate(1)?,
                    coordinate(2)?,
                    coordinate(3)?,
                ],
                landmarks: decode_f32(&landmarks)?,
                vector: row.get(5).map_err(|e| e.to_string())?,
            });
        }
        if prior.len() > MAX_DETECTIONS {
            return Ok(linked);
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
            if bytes == old.vector
                || next.embedding.len() != 128
                || !decode_f32(&old.vector)?
                    .iter()
                    .zip(&next.embedding)
                    .all(|(a, b)| (a - b).abs() <= VECTOR_EPSILON)
            {
                continue;
            }
            // An exact assignment on the incoming vector always takes priority.
            if person_for_face(db, &face_key(self.embedder_key, &old.vector))?.is_some()
                && person_for_face(db, &face_key(self.embedder_key, &bytes))?.is_none()
            {
                linked.insert(index, old.vector.clone());
            }
        }
        Ok(linked)
    }
}
