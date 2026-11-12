//! Explicit, generated-only native diagnostics. No app databases or library inputs.
use super::*;
use std::{io::Write, time::Instant};

pub(super) fn memory() -> serde_json::Value {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    counters.cb = size;
    // Windows' current-process pseudo handle; the API writes only this live buffer.
    assert_ne!(
        unsafe {
            GetProcessMemoryInfo(
                -1isize as _,
                (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX)
                    .cast::<PROCESS_MEMORY_COUNTERS>(),
                size,
            )
        },
        0,
        "Cannot measure this test process"
    );
    serde_json::json!({
        "workingSetBytes": counters.WorkingSetSize,
        "privateBytes": counters.PrivateUsage,
        "processPeakWorkingSetBytes": counters.PeakWorkingSetSize,
    })
}

fn fixture(index: usize) -> image::DynamicImage {
    let (width, height) = [(64, 64), (240, 80), (48, 192)][index];
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(
        width,
        height,
        |x, y| match index {
            0 => image::Rgb([
                (x * 255 / (width - 1)) as u8,
                (y * 255 / (height - 1)) as u8,
                64,
            ]),
            1 => image::Rgb(if x < width / 2 {
                [255, 0, 0]
            } else {
                [0, 0, 255]
            }),
            _ => image::Rgb(if (x / 8 + y / 8) % 2 == 0 {
                [255; 3]
            } else {
                [0; 3]
            }),
        },
    ))
}

fn compare(actual: &[f32], expected: &mut Option<Vec<f32>>) -> f32 {
    assert_eq!(actual.len(), 512);
    assert!(actual.iter().all(|v| v.is_finite()));
    let norm = actual
        .iter()
        .map(|v| f64::from(*v).powi(2))
        .sum::<f64>()
        .sqrt();
    assert!((norm - 1.0).abs() < 1e-5);
    match expected {
        None => {
            *expected = Some(actual.to_vec());
            0.0
        }
        Some(expected) => {
            let delta = actual
                .iter()
                .zip(expected)
                .map(|(a, b)| (a - *b).abs())
                .fold(0f32, f32::max);
            assert!(delta < 1e-5, "Native repeat/reload delta {delta}");
            delta
        }
    }
}

#[test]
#[ignore = "explicit bounded CPU reuse/reload and Windows memory probe; existing pinned models only"]
fn native_cpu_reuse_and_reload() {
    let root = verify_bundle(&PathBuf::from(
        std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").expect("existing pinned Gemma directory"),
    ))
    .unwrap();
    let output = PathBuf::from(
        std::env::var_os("OPENPHOTO_GEMMA_LIFETIME_OUTPUT")
            .expect("new report outside model directory"),
    );
    assert!(!output
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(root.canonicalize().unwrap()));
    // Reserve a new report. Existing reports, models and personal media are never replaced.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .unwrap();
    let queries = [
        "a colorful gradient square",
        "red and blue rectangles",
        "a black and white checkerboard",
    ];
    let mut images = [None, None, None];
    let mut texts = [None, None, None];
    let mut steps = vec![serde_json::json!({"phase":"before-load", "memory":memory()})];
    let started = Instant::now();
    let mut max_delta = 0f32;
    for cycle in 0..2 {
        let load = Instant::now();
        let mut session = GemmaSession::new(&root, Some("cpu")).unwrap();
        steps.push(serde_json::json!({"phase":"image-session-load", "cycle":cycle, "milliseconds":load.elapsed().as_millis(), "memory":memory()}));
        for pass in 0..2 {
            for (index, query) in queries.iter().enumerate() {
                let start = Instant::now();
                let vector = session.image(fixture(index)).unwrap();
                max_delta = max_delta.max(compare(&vector, &mut images[index]));
                steps.push(serde_json::json!({"phase":"image", "cycle":cycle,"pass":pass,"fixture":index,"milliseconds":start.elapsed().as_millis(),"memory":memory()}));
                let start = Instant::now();
                let vector = session.query(query).unwrap();
                max_delta = max_delta.max(compare(&vector, &mut texts[index]));
                steps.push(serde_json::json!({"phase":"query", "cycle":cycle,"pass":pass,"fixture":index,"milliseconds":start.elapsed().as_millis(),"memory":memory()}));
            }
        }
        drop(session);
        steps.push(
            serde_json::json!({"phase":"image-session-dropped", "cycle":cycle, "memory":memory()}),
        );
        let load = Instant::now();
        let mut session = GemmaSession::new_query(&root, Some("cpu")).unwrap();
        assert!(!session.inner.has_vision());
        steps.push(serde_json::json!({"phase":"query-session-load", "cycle":cycle,"milliseconds":load.elapsed().as_millis(),"memory":memory()}));
        for (index, query) in queries.iter().enumerate() {
            let start = Instant::now();
            let vector = session.query(query).unwrap();
            max_delta = max_delta.max(compare(&vector, &mut texts[index]));
            steps.push(serde_json::json!({"phase":"query-only", "cycle":cycle,"fixture":index,"milliseconds":start.elapsed().as_millis(),"memory":memory()}));
        }
        drop(session);
        steps.push(
            serde_json::json!({"phase":"query-session-dropped", "cycle":cycle,"memory":memory()}),
        );
    }
    verify_bundle(&root).unwrap();
    let fixture_fingerprints: Vec<_> = (0..3).map(|index| {
        let image = fixture(index).to_rgb8();
        serde_json::json!({"index":index,"width":image.width(),"height":image.height(),"rgbSha256":format!("{:x}",Sha256::digest(image.as_raw()))})
    }).collect();
    let vector_fingerprints = |vectors: &[Option<Vec<f32>>]| {
        vectors
            .iter()
            .map(|v| {
                let bytes: Vec<_> = v
                    .as_ref()
                    .unwrap()
                    .iter()
                    .flat_map(|value| value.to_le_bytes())
                    .collect();
                format!("{:x}", Sha256::digest(bytes))
            })
            .collect::<Vec<_>>()
    };
    let report = serde_json::json!({
        "schema":1,"kind":"native-gemma-cpu-reuse-reload","key":key(),
        "processId":std::process::id(),"fixtures":fixture_fingerprints,
        "imageVectorSha256":vector_fingerprints(&images),"queryVectorSha256":vector_fingerprints(&texts),
        "syntheticOnly":true,"device":"cpu","intraThreads":1,
        "cycles":2,"passesPerImageSession":2,"imageEncodes":12,"queryEncodes":18,
        "maxRepeatReloadDelta":max_delta,"tolerance":1e-5,
        "totalMilliseconds":started.elapsed().as_millis(),"steps":steps,
        "bundleReverified":true,"qualityAcceptance":false,"resourceAcceptance":"unresolved",
        "memoryScope":"Whole isolated test process; phase snapshots and OS process-lifetime peak working set. Not allocation ownership or proof of leak freedom."
    });
    file.write_all(&serde_json::to_vec_pretty(&report).unwrap())
        .unwrap();
    file.sync_all().unwrap();
}
