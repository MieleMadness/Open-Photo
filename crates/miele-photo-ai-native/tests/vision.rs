use miele_photo_ai_native::{Session, SessionOptions};
use std::{path::PathBuf, time::Instant};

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
    for compact in [false, true] {
        let mut session = Session::load(
            &root,
            if compact {
                options
                    .with_unpadded_vision()
                    .with_balanced_cpu_scheduling()
                    .with_parallel_cpu_load()
                    .with_per_image_cpu_arena()
                    .with_streamed_vision_weights()
                    .with_streamed_text_weights()
            } else {
                options
            },
            || Ok(env.clone()),
        )
        .unwrap();
        for (index, (w, h)) in shapes.into_iter().enumerate() {
            let rgb: Vec<_> = (0..w * h * 3)
                .map(|i| ((i * 71 + index as u32 * 3) % 256) as u8)
                .collect();
            let start = Instant::now();
            let result = session.image_rgb(w, h, &rgb).unwrap();
            let elapsed = start.elapsed();
            assert_eq!(result.len(), 512);
            assert!(result.iter().all(|v| v.is_finite()));
            if compact {
                let delta = result
                    .iter()
                    .zip(&reference[index])
                    .map(|(x, y): (&f32, &f32)| (x - y).abs())
                    .fold(0.0_f32, f32::max);
                println!("{w}x{h} unpadded {elapsed:?} delta {delta:e}");
                assert!(delta <= 1e-5);
            } else {
                println!("{w}x{h} padded {elapsed:?}");
                reference.push(result);
            }
        }
    }
}
