//! Portable inference boundary. No paths, network, model loading or persistence.
//! Offline consumes vector validation; model-space adapter adoption is pending.

use sha2::{Digest, Sha256};
use std::io::Read;

/// Observed asset metadata; callers must compare it with reviewed pins.
#[derive(Debug, PartialEq, Eq)]
pub struct AssetFingerprint {
    pub bytes: u64,
    pub sha256: String,
}

/// Hash a nonempty stream under the host's explicit ceiling, at most 2 GiB.
/// The returned digest is observational, not proof of provenance or approval.
pub fn fingerprint_asset(
    reader: impl Read,
    max_bytes: u64,
) -> Result<AssetFingerprint, &'static str> {
    if max_bytes == 0 || max_bytes > 2 * 1024 * 1024 * 1024 {
        return Err("Invalid AI asset size ceiling");
    }
    let mut limited = reader.take(max_bytes + 1);
    let mut buffer = [0_u8; 32 * 1024];
    let mut digest = Sha256::new();
    let mut total = 0_u64;
    loop {
        let count = match limited.read(&mut buffer) {
            Ok(count) => count,
            Err(_) => {
                buffer.fill(0);
                return Err("AI asset read failed");
            }
        };
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > max_bytes {
            buffer.fill(0);
            return Err("AI asset exceeds size ceiling");
        }
        digest.update(&buffer[..count]);
    }
    buffer.fill(0);
    if total == 0 {
        return Err("Empty AI asset");
    }
    Ok(AssetFingerprint {
        bytes: total,
        sha256: format!("{:x}", digest.finalize()),
    })
}

/// Verify exact pinned bytes. The pin must come from reviewed metadata.
/// Load the same verified bytes/held file; do not reopen a mutable path.
pub fn verify_asset(
    reader: impl Read,
    expected_sha256: &str,
    expected_bytes: u64,
) -> Result<(), &'static str> {
    if !hash(expected_sha256) || expected_bytes == 0 || expected_bytes > 1024 * 1024 * 1024 {
        return Err("Invalid pinned AI asset metadata");
    }
    let fingerprint = fingerprint_asset(reader, expected_bytes)?;
    if fingerprint.bytes != expected_bytes || fingerprint.sha256 != expected_sha256 {
        return Err("AI asset integrity verification failed");
    }
    Ok(())
}

/// Validate a runtime's f64 output before ranking or persisting it.
pub fn validate_vector(vector: &[f64], dimensions: usize) -> Result<(), &'static str> {
    if !(1..=4096).contains(&dimensions)
        || vector.len() != dimensions
        || vector.iter().any(|value| !value.is_finite())
        || !vector.iter().any(|value| *value != 0.0)
    {
        return Err("Invalid or incompatible embedding vector");
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddingSpace {
    bundle_sha256: String,
    tokenizer_sha256: String,
    preprocessing_revision: String,
    dimensions: usize,
}

fn hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl EmbeddingSpace {
    /// Stable, bounded cache identity covering every compatibility field.
    pub fn revision(&self) -> String {
        let mut digest = Sha256::new();
        digest.update(b"local-ai-contract.embedding-space.v1\0");
        digest.update(self.bundle_sha256.as_bytes());
        digest.update(self.tokenizer_sha256.as_bytes());
        digest.update((self.preprocessing_revision.len() as u32).to_le_bytes());
        digest.update(self.preprocessing_revision.as_bytes());
        digest.update((self.dimensions as u64).to_le_bytes());
        format!("local-ai-space-v1:{:x}", digest.finalize())
    }
    /// Derive a pair identity from ordered, independently reviewed asset pins.
    /// This does not read or verify the assets; adapters must call verify_asset.
    pub fn from_model_pair(
        text_sha256: &str,
        vision_sha256: &str,
        tokenizer_sha256: &str,
        preprocessing_revision: &str,
        dimensions: usize,
    ) -> Result<Self, &'static str> {
        if !hash(text_sha256) || !hash(vision_sha256) {
            return Err("Invalid pinned model-pair identity");
        }
        let mut digest = Sha256::new();
        digest.update(b"local-ai-contract.model-pair.v1\0");
        // Fixed-width canonical lowercase hex avoids ambiguous concatenation.
        digest.update(text_sha256.as_bytes());
        digest.update(vision_sha256.as_bytes());
        Self::new(
            &format!("{:x}", digest.finalize()),
            tokenizer_sha256,
            preprocessing_revision,
            dimensions,
        )
    }
    /// Compare only vectors from the exact same reviewed embedding space.
    /// Scaling each side first avoids overflow/underflow in dot products.
    pub fn similarity(
        &self,
        left: &[f64],
        other: &Self,
        right: &[f64],
    ) -> Result<f64, &'static str> {
        if !self.compatible_with(other) {
            return Err("Embedding spaces are incompatible");
        }
        validate_vector(left, self.dimensions)?;
        validate_vector(right, other.dimensions)?;
        let left_scale = left
            .iter()
            .fold(0.0_f64, |scale, value| scale.max(value.abs()));
        let right_scale = right
            .iter()
            .fold(0.0_f64, |scale, value| scale.max(value.abs()));
        let (mut dot, mut left_norm, mut right_norm) = (0.0, 0.0, 0.0);
        for (a, b) in left.iter().zip(right) {
            let a = a / left_scale;
            let b = b / right_scale;
            dot += a * b;
            left_norm += a * a;
            right_norm += b * b;
        }
        Ok((dot / (left_norm.sqrt() * right_norm.sqrt())).clamp(-1.0, 1.0))
    }
    /// Bundle digest must identify the reviewed text/vision model pair together.
    /// Preprocessing revision covers prompts, tokenization and image transforms.
    pub fn new(
        bundle: &str,
        tokenizer: &str,
        preprocessing: &str,
        dimensions: usize,
    ) -> Result<Self, &'static str> {
        if !hash(bundle)
            || !hash(tokenizer)
            || preprocessing.is_empty()
            || preprocessing.len() > 100
            || !preprocessing
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-:".contains(&b))
            || !(1..=4096).contains(&dimensions)
        {
            return Err("Invalid embedding-space identity");
        }
        Ok(Self {
            bundle_sha256: bundle.into(),
            tokenizer_sha256: tokenizer.into(),
            preprocessing_revision: preprocessing.into(),
            dimensions,
        })
    }

    pub fn compatible_with(&self, other: &Self) -> bool {
        self == other
    }

    /// Normalize using an f64 accumulator to avoid overflow on finite f32 inputs.
    pub fn normalize(&self, vector: &[f32]) -> Result<Vec<f32>, &'static str> {
        if vector.len() != self.dimensions || vector.iter().any(|v| !v.is_finite()) {
            return Err("Incompatible embedding vector");
        }
        let norm = vector
            .iter()
            .map(|v| f64::from(*v).powi(2))
            .sum::<f64>()
            .sqrt();
        if norm == 0.0 || !norm.is_finite() {
            return Err("Empty or invalid embedding vector");
        }
        Ok(vector
            .iter()
            .map(|v| (f64::from(*v) / norm) as f32)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fingerprints_preserve_host_limits_and_stop_at_one_extra_byte() {
        let bytes = b"synthetic-model";
        let result = fingerprint_asset(&bytes[..], 15).unwrap();
        assert_eq!(result.bytes, 15);
        assert_eq!(result.sha256, format!("{:x}", Sha256::digest(bytes)));
        let mut cursor = std::io::Cursor::new(b"oversized-asset");
        assert!(fingerprint_asset(&mut cursor, 3).is_err());
        assert_eq!(cursor.position(), 4);
        assert!(fingerprint_asset(&b""[..], 10).is_err());
        assert!(fingerprint_asset(&b"x"[..], 2 * 1024 * 1024 * 1024).is_ok());
        for limit in [0, 2 * 1024 * 1024 * 1024 + 1] {
            assert!(fingerprint_asset(&b"x"[..], limit).is_err());
        }
    }
    #[test]
    fn cache_revision_is_stable_bounded_and_covers_all_identity_fields() {
        let original = space('a', 'b', "fixture-v1", 512);
        assert_eq!(original.revision(), original.clone().revision());
        assert!(original.revision().starts_with("local-ai-space-v1:"));
        assert!(original.revision().len() < 200);
        for changed in [
            space('c', 'b', "fixture-v1", 512),
            space('a', 'c', "fixture-v1", 512),
            space('a', 'b', "fixture-v2", 512),
            space('a', 'b', "fixture-v1", 768),
        ] {
            assert_ne!(original.revision(), changed.revision());
        }
    }
    #[test]
    fn model_pair_identity_is_deterministic_ordered_and_preprocessing_bound() {
        let text = "a".repeat(64);
        let vision = "b".repeat(64);
        let tokenizer = "c".repeat(64);
        let pair =
            EmbeddingSpace::from_model_pair(&text, &vision, &tokenizer, "clip-v1", 512).unwrap();
        assert_eq!(
            pair.bundle_sha256,
            "90f693906991ca3cdf86fa1666e545e286e6be4151dbd5659e11d4ddd7b012ed"
        );
        assert!(pair.compatible_with(
            &EmbeddingSpace::from_model_pair(&text, &vision, &tokenizer, "clip-v1", 512).unwrap()
        ));
        for changed in [
            EmbeddingSpace::from_model_pair(&vision, &text, &tokenizer, "clip-v1", 512).unwrap(),
            EmbeddingSpace::from_model_pair(&text, &vision, &tokenizer, "clip-v2", 512).unwrap(),
            EmbeddingSpace::from_model_pair(&text, &vision, &"d".repeat(64), "clip-v1", 512)
                .unwrap(),
            EmbeddingSpace::from_model_pair(&text, &vision, &tokenizer, "clip-v1", 768).unwrap(),
        ] {
            assert!(!pair.compatible_with(&changed));
        }
        assert!(
            EmbeddingSpace::from_model_pair("main", &vision, &tokenizer, "clip-v1", 512).is_err()
        );
    }
    #[test]
    fn assets_require_exact_pinned_bytes_and_digest() {
        let digest = format!("{:x}", Sha256::digest(b"synthetic-model"));
        assert!(verify_asset(&b"synthetic-model"[..], &digest, 15).is_ok());
        for bytes in [
            &b"synthetic-mode"[..],
            &b"synthetic-model-extra"[..],
            &b"different-model"[..],
        ] {
            assert!(verify_asset(bytes, &digest, 15).is_err());
        }
        assert!(verify_asset(&b"synthetic-model"[..], &"a".repeat(64), 15).is_err());
        for count in [0, 1024 * 1024 * 1024 + 1] {
            assert!(verify_asset(&b""[..], &digest, count).is_err());
        }
        assert!(verify_asset(&b""[..], "main", 15).is_err());
    }
    #[test]
    fn asset_read_errors_fail_closed() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("synthetic failure"))
            }
        }
        assert!(verify_asset(Broken, &"a".repeat(64), 1).is_err());
    }
    #[test]
    fn similarity_requires_matching_identity_even_with_equal_dimensions() {
        let model = space('a', 'b', "fixture-v1", 2);
        assert!(model
            .similarity(&[1.0, 0.0], &space('c', 'b', "fixture-v1", 2), &[1.0, 0.0])
            .is_err());
        assert!(model.similarity(&[0.0, 0.0], &model, &[1.0, 0.0]).is_err());
        assert!(model.similarity(&[1.0], &model, &[1.0, 0.0]).is_err());
    }
    #[test]
    fn similarity_is_stable_at_extreme_finite_scales_and_known_directions() {
        let model = space('a', 'b', "fixture-v1", 2);
        for vector in [
            [f64::MAX, f64::MAX],
            [f64::MIN_POSITIVE, f64::MIN_POSITIVE],
            [f64::from_bits(1), f64::from_bits(1)],
        ] {
            assert!((model.similarity(&vector, &model, &vector).unwrap() - 1.0).abs() < 1e-12);
        }
        assert_eq!(
            model.similarity(&[1.0, 0.0], &model, &[0.0, 1.0]).unwrap(),
            0.0
        );
        assert_eq!(
            model.similarity(&[1.0, 0.0], &model, &[-1.0, 0.0]).unwrap(),
            -1.0
        );
    }
    #[test]
    fn runtime_vectors_require_exact_finite_nonzero_dimensions() {
        assert!(validate_vector(&[1.0, -2.0], 2).is_ok());
        for vector in [
            vec![0.0, 0.0],
            vec![f64::NAN, 1.0],
            vec![f64::INFINITY, 1.0],
            vec![1.0],
        ] {
            assert!(validate_vector(&vector, 2).is_err());
        }
        assert!(validate_vector(&[], 0).is_err());
        assert!(validate_vector(&vec![1.0; 4097], 4097).is_err());
    }
    fn space(
        bundle: char,
        tokenizer: char,
        preprocessing: &str,
        dimensions: usize,
    ) -> EmbeddingSpace {
        EmbeddingSpace::new(
            &bundle.to_string().repeat(64),
            &tokenizer.to_string().repeat(64),
            preprocessing,
            dimensions,
        )
        .unwrap()
    }
    #[test]
    fn same_dimensions_do_not_authorize_cross_model_or_preprocessing_reuse() {
        let original = space('a', 'b', "clip-v1", 512);
        assert!(original.compatible_with(&original.clone()));
        for changed in [
            space('c', 'b', "clip-v1", 512),
            space('a', 'c', "clip-v1", 512),
            space('a', 'b', "clip-v2", 512),
            space('a', 'b', "clip-v1", 768),
        ] {
            assert!(!original.compatible_with(&changed));
        }
    }
    #[test]
    fn rejects_unpinned_or_malformed_identities() {
        assert!(EmbeddingSpace::new("main", &"a".repeat(64), "clip-v1", 512).is_err());
        assert!(EmbeddingSpace::new(&"a".repeat(64), &"b".repeat(64), "", 512).is_err());
        for n in [0, 4097] {
            assert!(EmbeddingSpace::new(&"a".repeat(64), &"b".repeat(64), "v1", n).is_err());
        }
    }
    #[test]
    fn validates_and_normalizes_finite_vectors_without_input_mutation() {
        let model = space('a', 'b', "fixture-v1", 2);
        let input = [3.0, 4.0];
        assert_eq!(model.normalize(&input).unwrap(), vec![0.6, 0.8]);
        assert_eq!(input, [3.0, 4.0]);
        for bad in [
            vec![0.0, 0.0],
            vec![f32::NAN, 1.0],
            vec![f32::INFINITY, 1.0],
            vec![1.0],
        ] {
            assert!(model.normalize(&bad).is_err());
        }
        let large = model.normalize(&[f32::MAX, f32::MAX]).unwrap();
        assert!(large.iter().all(|v| v.is_finite()));
        assert!((large.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-6);
    }
}
