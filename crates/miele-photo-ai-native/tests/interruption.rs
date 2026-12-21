use miele_photo_ai_native::{Checkpoint, InferenceRun, Session, SessionOptions};
use std::{
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires the verified Open Photo CPU model bundle"]
fn interrupt_graphs_and_reuse_session() {
    interrupt_and_reuse(SessionOptions::new(true, 1).unwrap().without_cpu_arena());
}

#[test]
#[ignore = "requires the verified Open Photo CPU model bundle"]
fn interrupt_streamed_graphs_and_reuse_session() {
    interrupt_and_reuse(streamed(1));
}

#[test]
#[ignore = "requires the verified Open Photo CPU model bundle"]
fn interrupt_per_image_graphs_and_reuse_session() {
    interrupt_and_reuse(streamed(4).with_per_image_cpu_arena());
}

#[test]
#[ignore = "requires the verified Open Photo CPU model bundle"]
fn interrupt_larger_vision_blocks_and_reuse_session() {
    interrupt_and_reuse(streamed(4).with_larger_vision_blocks());
}

fn streamed(threads: usize) -> SessionOptions {
    SessionOptions::new(true, threads)
        .unwrap()
        .without_cpu_arena()
        .with_balanced_cpu_scheduling()
        .with_streamed_text_weights()
        .with_streamed_vision_weights()
}

fn interrupt_and_reuse(options: SessionOptions) {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let mut session = Session::load(&root, options.with_unpadded_vision(), || {
        static ENV: std::sync::OnceLock<Result<ort::environment::Environment, String>> =
            std::sync::OnceLock::new();
        ENV.get_or_init(|| {
            ort::init()
                .with_name("Cancellation test")
                .with_telemetry(false)
                .build()
                .map_err(|e| e.to_string())
        })
        .clone()
    })
    .unwrap();
    let text = "a red square";
    // A warm short query can finish before the stop thread wakes. Only the
    // query being interrupted needs a longer generated sequence.
    let long_query = "a b ".repeat(120);
    let rgb = [255, 0, 0].repeat(64 * 64);
    let reference = session.query(text).unwrap();
    let pixels: std::sync::Arc<[u8]> = rgb.clone().into();
    let weak = std::sync::Arc::downgrade(&pixels);
    let stopped = session.image_rgb_with_run(64, 64, pixels, None, |point| {
        if point == Checkpoint::Vision {
            assert!(weak.upgrade().is_none(), "pixels retained during inference");
            return Err("before vision".into());
        }
        Ok(())
    });
    assert_eq!(stopped.unwrap_err(), "before vision");

    for target in [Checkpoint::Query, Checkpoint::Vision, Checkpoint::ImageText] {
        let run = InferenceRun::new().unwrap();
        let (tx, rx) = mpsc::channel();
        let started = Instant::now();
        let (error, requested, call_time, returned) = thread::scope(|scope| {
            let handle = &run;
            let stopper = scope.spawn(move || {
                rx.recv_timeout(Duration::from_secs(120)).unwrap();
                thread::sleep(Duration::from_millis(50));
                let requested = Instant::now();
                handle.terminate().unwrap();
                (requested, requested.elapsed())
            });
            let check = |point| {
                if point == target {
                    tx.send(()).unwrap();
                }
                Ok(())
            };
            let error = match target {
                Checkpoint::Query => session.query_with_run(&long_query, Some(&run), check),
                _ => session.image_rgb_with_run(64, 64, &rgb, Some(&run), check),
            }
            .unwrap_err();
            // ImageText follows a full vision pass. Time the return before
            // joining the stop thread so neither cost counts as cancellation.
            let returned = Instant::now();
            let (requested, call_time) = stopper.join().unwrap();
            (error, requested, call_time, returned)
        });
        let stop_to_return = returned
            .checked_duration_since(requested)
            .expect("inference failed before Stop");
        println!(
            "{target:?} before Stop {:?}, terminate call {call_time:?}, Stop to return {stop_to_return:?}: {error}",
            requested.duration_since(started)
        );
        assert!(error.to_lowercase().contains("terminat"), "{error}");
        let next = InferenceRun::new().unwrap();
        run.terminate().unwrap();
        let actual = session
            .query_with_run(text, Some(&next), |_| Ok(()))
            .unwrap();
        assert_eq!(reference.len(), 512);
        assert_eq!(actual.len(), reference.len());
        assert!(actual
            .iter()
            .zip(&reference)
            .all(|(a, b)| (a - b).abs() <= 1e-5));
    }
    let actual = session.image_rgb(64, 64, &rgb).unwrap();
    assert_eq!(actual.len(), 512);
    assert!(actual.iter().all(|x| x.is_finite()));
}
