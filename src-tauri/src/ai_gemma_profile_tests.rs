//! Phase measurements only; clocks and profile fields are absent from shipping builds.
use super::*;
use std::{io::Write, time::Instant};

#[test]
#[ignore = "explicit generated-only phase probe with an existing pinned bundle and new output path"]
fn native_cpu_phase_profile() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("existing bundle"));
    let output =
        PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_PHASE_OUTPUT").expect("new report"));
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(root.canonicalize().unwrap()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .unwrap();
    let label = std::env::var("OPENPHOTO_GEMMA_PROFILE_LABEL").expect("explicit build label");
    assert!(matches!(
        label.as_str(),
        "ordinary-test" | "optimized-hotpaths-test"
    ));
    let start = Instant::now();
    let mut session = GemmaSession::new(&root, Some("cpu")).unwrap();
    let mut steps = vec![
        serde_json::json!({"phase":"image-session-load","milliseconds":start.elapsed().as_millis(),"stages":session.load_profile}),
    ];
    let mut images = Vec::<Vec<f32>>::new();
    let mut queries = Vec::<Vec<f32>>::new();
    for pass in 0..2 {
        let start = Instant::now();
        let image = session
            .image(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                64,
                64,
                image::Rgb([255, 0, 0]),
            )))
            .unwrap();
        steps.push(serde_json::json!({"phase":"image","pass":pass,"milliseconds":start.elapsed().as_millis(),"stages":session.image_profile}));
        let start = Instant::now();
        let query = session.query("a completely red square").unwrap();
        steps.push(serde_json::json!({"phase":"query","pass":pass,"milliseconds":start.elapsed().as_millis()}));
        images.push(image);
        queries.push(query);
    }
    drop(session);
    let start = Instant::now();
    let mut session = GemmaSession::new_query(&root, Some("cpu")).unwrap();
    assert!(session.vision.is_none());
    steps.push(serde_json::json!({"phase":"query-session-load","milliseconds":start.elapsed().as_millis(),"stages":session.load_profile}));
    let start = Instant::now();
    queries.push(session.query("a completely red square").unwrap());
    steps
        .push(serde_json::json!({"phase":"query-only","milliseconds":start.elapsed().as_millis()}));
    drop(session);
    let mut max_delta = 0f32;
    for vectors in [&images, &queries] {
        for vector in vectors {
            assert_eq!(vector.len(), 512);
            assert!(vector.iter().all(|v| v.is_finite()));
            let norm = vector
                .iter()
                .map(|v| f64::from(*v).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!((norm - 1.).abs() < 1e-5);
            for (a, b) in vector.iter().zip(&vectors[0]) {
                max_delta = max_delta.max((a - b).abs());
            }
        }
    }
    assert!(max_delta < 1e-5);
    verify_bundle(&root).unwrap();
    let report = serde_json::json!({"schema":1,"kind":"native-gemma-phase-profile","appVersion":env!("CARGO_PKG_VERSION"),"buildLabel":label,"debugAssertions":cfg!(debug_assertions),"key":key(),"device":"cpu","intraThreads":1,"syntheticOnly":true,"imageEncodes":2,"queryEncodes":3,"maxRepeatDelta":max_delta,"tolerance":1e-5,"image":images[0],"query":queries[0],"steps":steps,"bundleReverified":true,"releaseBenchmark":false,"resourceAcceptance":"unresolved"});
    file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    file.sync_all().unwrap();
}
