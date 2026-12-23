use miele_photo_ai_native::{Session, SessionOptions};
use std::{path::PathBuf, time::Instant};

#[cfg(feature = "diagnostics")]
#[test]
#[ignore = "synthetic CPU operator profile, verified local bundle and new trace directory"]
fn profile_streamed_vision() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let dir = PathBuf::from(std::env::var_os("OPENPHOTO_VISION_TRACE").unwrap());
    let env = ort::init()
        .with_name("Vision profile")
        .with_telemetry(false)
        .build()
        .unwrap();
    let options = SessionOptions::new(true, 4)
        .unwrap()
        .without_cpu_arena()
        .with_unpadded_vision()
        .with_balanced_cpu_scheduling()
        .with_parallel_cpu_load()
        .with_streamed_vision_weights()
        .with_streamed_text_weights();
    let mut session = Session::load_profiled(&root, options, || Ok(env), &dir).unwrap();
    let rgb: Vec<_> = (0..60 * 80 * 3).map(|i| (i * 71) as u8).collect();
    let result = session.image_rgb(60, 80, &rgb).unwrap();
    assert_eq!(result.len(), 512);
    assert!(result.iter().all(|v| v.is_finite()));
    assert_eq!(session.finish_profiles().unwrap().len(), 2);
}

#[test]
#[ignore = "requires the verified local CPU bundle"]
fn unpadded_vision_matches_full_length() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let env = ort::init()
        .with_name("Vision parity")
        .with_telemetry(false)
        .build()
        .unwrap();
    let options = SessionOptions::new(true, 4).unwrap().without_cpu_arena();
    let shapes = [
        (32, 32),
        (64, 8),
        (3, 4),
        (1, 72),
        (280, 1),
        (9, 16),
        (2, 3),
    ];
    let mut reference = Vec::new();
    let compact = options
        .with_unpadded_vision()
        .with_balanced_cpu_scheduling()
        .with_parallel_cpu_load()
        .with_streamed_vision_weights()
        .with_streamed_text_weights();
    for (label, policy) in [
        ("padded", options),
        ("padded-stream", options.with_streamed_vision_weights()),
        ("compact", compact),
        ("per-image", compact.with_per_image_cpu_arena()),
        ("larger-blocks", compact.with_larger_vision_blocks()),
    ] {
        let mut session = Session::load(&root, policy, || Ok(env.clone())).unwrap();
        for (index, (w, h)) in shapes.into_iter().enumerate() {
            let rgb: Vec<_> = (0..w * h * 3)
                .map(|i| ((i * 71 + index as u32 * 3) % 256) as u8)
                .collect();
            let start = Instant::now();
            let result = session.image_rgb(w, h, &rgb).unwrap();
            let elapsed = start.elapsed();
            assert_eq!(result.len(), 512);
            assert!(result.iter().all(|v| v.is_finite()));
            if label != "padded" {
                let delta = result
                    .iter()
                    .zip(&reference[index])
                    .map(|(x, y): (&f32, &f32)| (x - y).abs())
                    .fold(0.0_f32, f32::max);
                println!("{w}x{h} {label} {elapsed:?} delta {delta:e}");
                assert!(delta <= 1e-5);
            } else {
                println!("{w}x{h} padded {elapsed:?}");
                reference.push(result);
            }
        }
    }
}
