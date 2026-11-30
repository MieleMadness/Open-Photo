//! Explicit local quality probe for authorized fixture copies.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

#[derive(Deserialize)]
pub(crate) struct QualityFixture {
    pub id: String,
    pub file: String,
    kind: String,
    sha256: String,
    pub subject: Option<String>,
    pub expected: Option<Vec<String>>,
}

fn verify_fixture(root: &Path, fixture: &QualityFixture) {
    assert_eq!(fixture.file, format!("{}.png", fixture.id));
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

#[test]
#[ignore = "explicit local corpus and pinned model bundle required"]
fn authorized_people_and_ocr_quality_probe() {
    let path = |name| std::path::PathBuf::from(std::env::var_os(name).unwrap());
    let root = fs::canonicalize(path("OPENPHOTO_QUALITY_FIXTURES")).unwrap();
    let destination = path("OPENPHOTO_QUALITY_REPORT");
    let output_parent = fs::canonicalize(destination.parent().unwrap()).unwrap();
    assert!(!output_parent.starts_with(&root));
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
    let (portraits, text): (Vec<_>, Vec<_>) =
        fixtures.iter().partition(|fixture| fixture.kind == "face");
    assert!(portraits.len() >= 2 && !text.is_empty());
    assert!(text.iter().all(|fixture| fixture.kind == "ocr"));
    crate::ai_models::configure_bundled_directory(path("OPENPHOTO_AI_BUNDLE_DIRECTORY"));
    let faces = crate::ai_faces::quality_report(&root, &portraits).unwrap();
    let ocr = crate::ai_ocr::quality_report(&root, &text).unwrap();
    for fixture in &fixtures {
        verify_fixture(&root, fixture);
    }
    assert_eq!(fs::read(root.join("fixtures.json")).unwrap(), bytes);
    let report = serde_json::json!({
        "appVersion": env!("CARGO_PKG_VERSION"),
        "fixtureSha256": format!("{:x}", Sha256::digest(bytes)),
        "provider": "cpu",
        "faces": faces,
        "ocr": ocr
    });
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .unwrap();
    serde_json::to_writer_pretty(&mut output, &report).unwrap();
    output.flush().unwrap();
}
