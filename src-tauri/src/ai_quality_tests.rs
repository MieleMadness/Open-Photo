//! Explicit local quality probe for authorized fixture copies.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[path = "ai_provider_tests.rs"]
pub(crate) mod providers;

#[derive(Deserialize)]
pub(crate) struct QualityFixture {
    pub id: String,
    pub file: String,
    kind: String,
    sha256: String,
    pub subject: Option<String>,
    pub expected: Option<Vec<String>>,
    pub expected_faces: Option<usize>,
}

fn verify_fixture(root: &Path, fixture: &QualityFixture) {
    // Keep the original encoded bytes for licensed group photos.
    assert!(
        fixture.file == format!("{}.png", fixture.id)
            || (fixture.kind == "face" && fixture.file == format!("{}.jpg", fixture.id))
    );
    assert!(!fixture.id.is_empty() && fixture.id.len() <= 80);
    assert!(fixture
        .id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'));
    let path = root.join(&fixture.file);
    let source = crate::safe_media_path(root.to_str().unwrap(), path.to_str().unwrap()).unwrap();
    assert!(source.metadata().unwrap().len() <= 16 * 1024 * 1024);
    let actual = Sha256::digest(fs::read(source).unwrap());
    assert_eq!(format!("{actual:x}"), fixture.sha256, "{}", fixture.id);
}

fn configured_path(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).expect(name))
}

fn load_quality_fixtures() -> (PathBuf, Vec<u8>, Vec<QualityFixture>) {
    let root = fs::canonicalize(configured_path("OPENPHOTO_QUALITY_FIXTURES")).unwrap();
    let destination = configured_path("OPENPHOTO_QUALITY_REPORT");
    assert!(!fs::canonicalize(destination.parent().unwrap())
        .unwrap()
        .starts_with(&root));
    assert!(!destination.exists());
    let manifest = root.join("fixtures.json");
    assert!(manifest.metadata().unwrap().len() <= 128 * 1024);
    let bytes = fs::read(manifest).unwrap();
    let fixtures: Vec<QualityFixture> = serde_json::from_slice(&bytes).unwrap();
    assert!(!fixtures.is_empty() && fixtures.len() <= 64);
    let mut ids = std::collections::HashSet::new();
    for fixture in &fixtures {
        assert!(ids.insert(&fixture.id));
        verify_fixture(&root, fixture);
    }
    crate::ai_models::configure_bundled_directory(configured_path("OPENPHOTO_AI_BUNDLE_DIRECTORY"));
    (root, bytes, fixtures)
}

fn finish_quality_probe(
    root: &Path,
    bytes: &[u8],
    fixtures: &[QualityFixture],
    report: serde_json::Value,
) {
    for fixture in fixtures {
        verify_fixture(root, fixture);
    }
    assert_eq!(fs::read(root.join("fixtures.json")).unwrap(), bytes);
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(configured_path("OPENPHOTO_QUALITY_REPORT"))
        .unwrap();
    serde_json::to_writer_pretty(&mut output, &report).unwrap();
    output.flush().unwrap();
}

#[test]
#[ignore = "explicit local corpus and pinned model bundle required"]
fn authorized_people_and_ocr_quality_probe() {
    let (root, bytes, fixtures) = load_quality_fixtures();
    let (portraits, text): (Vec<_>, Vec<_>) =
        fixtures.iter().partition(|fixture| fixture.kind == "face");
    assert!(portraits.len() >= 2 && !text.is_empty());
    assert!(text.iter().all(|fixture| fixture.kind == "ocr"));
    let faces = crate::ai_faces::quality_report(&root, &portraits).unwrap();
    let device = std::env::var("OPENPHOTO_OCR_PROBE_DEVICE").unwrap_or_else(|_| "cpu".into());
    let ocr = crate::ai_ocr::quality_report(&root, &text, &device).unwrap();
    let report = serde_json::json!({
        "appVersion": env!("CARGO_PKG_VERSION"),
        "fixtureSha256": format!("{:x}", Sha256::digest(&bytes)),
        "provider": (device == "cpu").then_some("cpu"),
        "facesProvider": "cpu",
        "ocrRequestedDevice": device,
        "ocrProvider": (device == "cpu").then_some("cpu"),
        "faces": faces,
        "ocr": ocr
    });
    finish_quality_probe(&root, &bytes, &fixtures, report);
}

#[test]
#[ignore = "explicit labeled OCR fixtures and pinned model bundle required"]
fn ocr_tile_quality_probe() {
    let (root, bytes, fixtures) = load_quality_fixtures();
    assert!(fixtures.iter().all(|fixture| fixture.kind == "ocr"));
    let result = crate::ai_ocr::tile_quality_report(&root, &fixtures).unwrap();
    finish_quality_probe(
        &root,
        &bytes,
        &fixtures,
        serde_json::json!({
            "provider": "cpu",
            "fixtureSha256": format!("{:x}", Sha256::digest(&bytes)),
            "result": result,
        }),
    );
}

#[test]
#[ignore = "explicit labeled People fixtures and pinned model bundle required"]
fn face_resolution_confirmation_probe() {
    let (root, bytes, fixtures) = load_quality_fixtures();
    let images: Vec<_> = fixtures
        .iter()
        .filter(|fixture| fixture.kind == "face")
        .collect();
    assert!(!images.is_empty());
    let device = std::env::var("OPENPHOTO_PEOPLE_PROBE_DEVICE").unwrap_or_else(|_| "cpu".into());
    let result = crate::ai_faces::confirmation_quality_report(&root, &images, &device).unwrap();
    finish_quality_probe(
        &root,
        &bytes,
        &fixtures,
        serde_json::json!({
            "appVersion": env!("CARGO_PKG_VERSION"),
            "fixtureSha256": format!("{:x}", Sha256::digest(&bytes)),
            "requestedDevice": device,
            "provider": (device == "cpu").then_some("cpu"),
            "result": result
        }),
    );
}

#[test]
#[ignore = "explicit labeled OCR fixtures and pinned model bundle required"]
fn ocr_recognition_quality_probe() {
    let (root, bytes, fixtures) = load_quality_fixtures();
    let text: Vec<_> = fixtures.iter().filter(|item| item.kind == "ocr").collect();
    assert!(!text.is_empty());
    let ocr = crate::ai_ocr::quality_report(&root, &text, "cpu").unwrap();
    finish_quality_probe(
        &root,
        &bytes,
        &fixtures,
        serde_json::json!({
            "appVersion": env!("CARGO_PKG_VERSION"),
            "fixtureSha256": format!("{:x}", Sha256::digest(&bytes)),
            "ocrProvider": "cpu",
            "ocr": ocr,
        }),
    );
}
