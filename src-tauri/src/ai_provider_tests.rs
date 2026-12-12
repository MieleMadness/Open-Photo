//! Opt-in paired provider measurement. No application database or saved embeddings.
use super::{configured_path, finish_quality_probe, load_quality_fixtures};
use crate::{ai_faces, ai_models, ai_ocr, ai_runtime};
use ort::session::Session;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

fn profiled_session(dir: &Path, device: &str, model: &str) -> Session {
    let env = ai_runtime::environment().unwrap();
    let path = ai_models::installed_model_path(model).unwrap();
    ai_runtime::with_cpu_fallback(
        Some(device),
        || Ok(()),
        |mode| {
            let builder = Session::builder(&env).map_err(|e| e.to_string())?;
            // Keep a failed attempt's profile separate from the successful retry.
            let suffix = if mode == device { "" } else { "_cpu_retry" };
            ai_runtime::configure_session(builder, Some(mode))?
                .with_profiling(dir.join(format!("{model}-{device}{suffix}")))
                .map_err(|e| e.to_string())?
                .commit_from_file(&path)
                .map_err(|e| e.to_string())
        },
    )
    .unwrap()
}

fn kernel_counts(events: &[Value]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for event in events {
        if event["cat"] != "Node"
            || event["ph"] != "X"
            || !event["name"]
                .as_str()
                .is_some_and(|s| s.ends_with("_kernel_time"))
        {
            continue;
        }
        let provider = event["args"]["provider"].as_str().unwrap_or("");
        let name = if provider.is_empty() {
            "unattributed"
        } else {
            provider
        };
        *counts.entry(name.to_owned()).or_default() += 1;
    }
    counts
}

fn finish(session: &mut Session, dir: &Path) -> Value {
    summarize_trace(Path::new(&session.end_profiling().unwrap()), dir)
}

pub(crate) fn summarize_trace(file: &Path, dir: &Path) -> Value {
    let file = fs::canonicalize(file).unwrap();
    assert_eq!(file.parent(), Some(dir));
    let bytes = fs::read(&file).unwrap();
    let events: Vec<Value> = serde_json::from_slice(&bytes).unwrap();
    let counts = kernel_counts(&events);
    assert!(!counts.is_empty(), "No kernel events in {file:?}");
    json!({"file": file.file_name().unwrap().to_str().unwrap(),
        "sha256": format!("{:x}", Sha256::digest(&bytes)), "kernels": counts})
}

#[test]
fn profile_counts_use_complete_node_events_only() {
    let events = [
        json!({"cat":"Session","ph":"X","name":"load_kernel_time","args":{"provider":"DmlExecutionProvider"}}),
        json!({"cat":"Node","ph":"X","name":"run_fence_before","args":{"provider":"DmlExecutionProvider"}}),
        json!({"cat":"Node","ph":"B","name":"run_kernel_time","args":{"provider":"DmlExecutionProvider"}}),
        json!({"cat":"Node","ph":"X","name":"run_kernel_time","args":{"provider":"CPUExecutionProvider"}}),
        json!({"cat":"Node","ph":"X","name":"other_kernel_time"}),
    ];
    assert_eq!(
        kernel_counts(&events),
        BTreeMap::from([
            ("CPUExecutionProvider".to_owned(), 1),
            ("unattributed".to_owned(), 1)
        ])
    );
}

#[test]
#[ignore = "requires a verified mixed corpus, pinned models and a fresh report path"]
fn paired_provider_probe() {
    let (root, bytes, fixtures) = load_quality_fixtures();
    let face_keys = ai_models::validate_supported_face_bundle().unwrap();
    // The independent group corpus is People-only and exercises explicit
    // rescans as well as the regular index path.
    let groups = fixtures.iter().all(|f| f.kind == "face");
    let ocr_keys = (!groups).then(|| ai_models::validate_supported_ocr_bundle().unwrap());
    let trace_dir = configured_path("OPENPHOTO_QUALITY_REPORT").with_extension("traces");
    fs::create_dir(&trace_dir).unwrap();
    let dir = fs::canonicalize(trace_dir).unwrap();
    let mut observations = Vec::new();
    let mut traces = serde_json::Map::new();
    for (kind, first, second) in [
        ("face", "faces", "face_embedder"),
        ("ocr", "ocr", "ocr_recognizer"),
    ] {
        if groups && kind == "ocr" {
            continue;
        }
        let mut cpu = (
            profiled_session(&dir, "cpu", first),
            profiled_session(&dir, "cpu", second),
        );
        let mut auto = (
            profiled_session(&dir, "auto", first),
            profiled_session(&dir, "auto", second),
        );
        let mut images = fixtures.iter().filter(|f| f.kind == kind).peekable();
        assert!(images.peek().is_some(), "Missing {kind} fixtures");
        for (index, item) in images.enumerate() {
            let path = root.join(&item.file);
            let input = (root.to_str().unwrap(), path.to_str().unwrap());
            let result = if kind == "face" {
                ai_faces::compare_providers(&mut cpu, &mut auto, input, index == 0, groups)
            } else {
                ai_ocr::compare_providers(&mut cpu, &mut auto, input, index == 0)
            };
            observations.push(json!({"id": item.id, "kind": kind, "result":result}));
        }
        for (device, (mut detector, mut secondary)) in [("cpu", cpu), ("auto", auto)] {
            traces.insert(format!("{first}-{device}"), finish(&mut detector, &dir));
            traces.insert(format!("{second}-{device}"), finish(&mut secondary, &dir));
        }
    }
    finish_quality_probe(
        &root,
        &bytes,
        &fixtures,
        json!({
            "fixtureSha256":format!("{:x}",Sha256::digest(&bytes)), "runtime":ort::info(),
            "appVersion":env!("CARGO_PKG_VERSION"), "faceKeys":face_keys, "ocrKeys":ocr_keys,
            "traces":traces,"observations":observations
        }),
    );
}
