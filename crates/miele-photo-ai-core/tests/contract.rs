use miele_photo_ai_core::*;
use sha2::{Digest, Sha256};

#[test]
fn asset_names_share_offline_pack_path_safety_rules() {
    for name in [
        "onnx/model_quantized.onnx",
        "tokenizer.json",
        "legal/Apache-2.0.txt",
    ] {
        assert!(valid_asset_name(name));
    }
    for name in [
        "",
        "/root/model",
        "../model",
        "a/../model",
        "a/./model",
        "a//model",
        "a/",
        "C:/model",
        "a\\model",
        "file\0.onnx",
        "model:stream",
        "é.onnx",
    ] {
        assert!(!valid_asset_name(name), "{name:?}");
    }
    assert!(!valid_asset_name(&"x".repeat(181)));
}

#[test]
fn rgb_contract_matches_verified_reference_bytes() {
    let mut rgb = vec![0u8; 64 * 64 * 3];
    for pixel in rgb.chunks_exact_mut(3) {
        pixel[0] = 255;
    }
    let inputs = prepare_rgb(64, 64, &rgb).unwrap();
    assert_eq!(inputs.pixel_values.len(), MAX_PATCHES * 768);
    assert_eq!(inputs.pixel_position_ids.len(), MAX_PATCHES * 2);
    assert_eq!(inputs.soft_tokens, 256);
    let bytes: Vec<_> = inputs
        .pixel_values
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes)),
        "9d1b1dce9dcf65865949ae45b6617f62ad88b74abb1662e18dfc5d8910f6fe21"
    );
    let bytes: Vec<_> = inputs
        .pixel_position_ids
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes)),
        "934c56f857c80d9b0b401aab88a02ba083e0260b922535150e9847071e3c74bc"
    );
    assert_eq!(&inputs.pixel_position_ids[..4], &[0, 0, 1, 0]);
    assert_eq!(inputs.pixel_position_ids[2304 * 2], -1);
}

#[test]
fn invalid_raw_buffers_fail_before_allocation_and_extreme_aspects_remain_bounded() {
    for (width, height, bytes) in [
        (0, 2, &[][..]),
        (1, 1, &[0, 0][..]),
        (1, 1, &[0, 0, 0, 0][..]),
        (u32::MAX, u32::MAX, &[][..]),
        (50_000_001, 1, &[][..]),
    ] {
        assert!(prepare_rgb(width, height, bytes).is_err());
    }
    for (width, height) in [(1, 20_000), (20_000, 1)] {
        let inputs = prepare_rgb(width, height, &vec![0; (width * height * 3) as usize]).unwrap();
        assert!(inputs.soft_tokens <= 280);
        assert_eq!(inputs.pixel_values.len(), MAX_PATCHES * 768);
    }
}

#[test]
fn wrong_dimensions_and_nonfinite_values_fail_before_normalization() {
    assert!(normalize_embedding(&[1.; 512]).is_err());
    assert!(normalize_embedding(&[0.; 768]).is_err());
    let mut values = vec![0.; 768];
    values[0] = 3.;
    values[1] = 4.;
    values[600] = 10.;
    let vector = normalize_embedding(&values).unwrap();
    assert_eq!(vector.len(), 512);
    assert!((vector[0] - 0.6).abs() < 1e-7 && (vector[1] - 0.8).abs() < 1e-7);
    values[600] = f32::NAN;
    assert!(normalize_embedding(&values).is_err());
    values[600] = f32::INFINITY;
    assert!(normalize_embedding(&values).is_err());
}

#[test]
fn query_prefix_and_unicode_limit_are_shared_by_consumers() {
    assert_eq!(
        search_query("  a red photo  ").unwrap(),
        "task: search result | query: a red photo"
    );
    assert!(search_query(" ").is_err());
    assert!(search_query(&"é".repeat(500)).is_ok());
    assert!(search_query(&"é".repeat(501)).is_err());
    assert_eq!(NATIVE_DIMENSIONS, 768);
    assert_eq!(OUTPUT_DIMENSIONS, 512);
    assert_eq!(
        MODEL_KEY,
        "embeddinggemma2-daa72c51243991dfcaf9f9137d2c573d8f7790c0-q8-affine64-v1-512"
    );
}
