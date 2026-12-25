//! Typed query cost for one text-only configuration per process.
//!   OPENPHOTO_GEMMA_BUNDLE, OPENPHOTO_QUERY_MODE=app|streamed|search, OPENPHOTO_QUERY_THREADS=1|2|4
//!   OPENPHOTO_QUERY_REFERENCE=<file>, written by the first run and compared by the others
//!   OPENPHOTO_QUERY_LOAD=0..6, busy threads beside `profile_first_queries`
#![cfg(feature = "diagnostics")]
use miele_photo_ai_native::{Session, SessionOptions};
use std::{path::PathBuf, time::Instant};

const QUERIES: [&str; 5] = [
    "beach",
    "a red photograph",
    "children playing football in the park at sunset",
    "Grand-mère qui prépare un gâteau d'anniversaire 日本 🎂",
    "an old family photograph of six people sitting around a long wooden table in a garden, with paper lanterns in the trees, two dogs under the table, a white house behind them and a child in a blue coat holding a birthday cake with candles",
];

fn environment() -> Result<ort::environment::Environment, String> {
    static ENVIRONMENT: std::sync::OnceLock<ort::environment::Environment> =
        std::sync::OnceLock::new();
    Ok(ENVIRONMENT
        .get_or_init(|| {
            ort::init()
                .with_name("query-latency")
                .with_telemetry(false)
                .build()
                .unwrap()
        })
        .clone())
}
fn ms(start: Instant) -> f64 {
    (start.elapsed().as_secs_f64() * 10_000.0).round() / 10.0
}
fn at(samples: &[f64], p: f64) -> f64 {
    let mut samples = samples.to_vec();
    samples.sort_by(f64::total_cmp);
    samples[((samples.len() as f64 * p).ceil() as usize).max(1) - 1]
}

/// Stands in for other programs. Ends with the test.
struct Busy(
    std::sync::Arc<std::sync::atomic::AtomicBool>,
    Vec<std::thread::JoinHandle<()>>,
);
impl Busy {
    fn start(threads: usize) -> Self {
        use std::sync::atomic::{AtomicBool, Ordering};
        assert!(threads <= 6, "leave processors free for the PC");
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let work = (0..threads).map(|_| {
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut data = vec![1_u64; 1 << 19];
                while !stop.load(Ordering::Relaxed) {
                    for value in &mut data {
                        *value = value.wrapping_mul(31).rotate_left(7);
                    }
                    std::hint::black_box(&mut data);
                }
            })
        });
        let work = work.collect();
        Self(stop, work)
    }
}
impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
        for thread in self.1.drain(..) {
            let _ = thread.join();
        }
    }
}

/// Where the time of a first query goes, over 25 loads in about 20 s.
#[test]
#[ignore = "verified local bundle, generated text, one configuration per process"]
fn profile_first_queries() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let load = std::env::var("OPENPHOTO_QUERY_LOAD").map_or(0, |n| n.parse().unwrap());
    let options = SessionOptions::new(false, 1)
        .unwrap()
        .with_streamed_text_weights()
        .without_cpu_arena()
        .with_held_files()
        .with_overlapped_query_load();
    let _busy = Busy::start(load);
    let mut rows: Vec<(&str, Vec<f64>)> = Vec::new();
    let mut add = |name, value| match rows.iter_mut().find(|row| row.0 == name) {
        Some(row) => row.1.push(value),
        None => rows.push((name, vec![value])),
    };
    for i in 0..25 {
        let start = Instant::now();
        let mut session = Session::load(&root, options, environment).unwrap();
        let loaded = ms(start);
        let first = session.query(QUERIES[i % 5]).unwrap();
        let total = ms(start);
        let again = Instant::now();
        assert_eq!(session.query(QUERIES[i % 5]).unwrap(), first);
        let again = ms(again);
        let profile = serde_json::to_value(session.load_profile()).unwrap();
        let verification = &profile["verification"];
        let part = |bytes: u64, key: &str| {
            let files = verification["artifacts"].as_array().unwrap();
            let file = files.iter().find(|file| file["bytes"] == bytes).unwrap();
            file[key].as_f64().unwrap() / 1000.0
        };
        add("total", total);
        add("load", loaded);
        add("first query", total - loaded);
        add("second query", again);
        add("verify", verification["wall_us"].as_f64().unwrap() / 1000.0);
        add("text weights read", part(313_724_928, "read_us"));
        add("text weights hash", part(313_724_928, "hash_us"));
        add("image weights", part(195_228_672, "wall_us"));
        add("tokenizer file", part(32_170_510, "wall_us"));
        add("tokenizer parse", profile["tokenizer_ms"].as_f64().unwrap());
        add("environment", profile["environment_ms"].as_f64().unwrap());
        add("graph", profile["text_graph_ms"].as_f64().unwrap());
    }
    for (name, values) in rows {
        println!(
            "QUERY PROFILE busy {load} {name}: median {:.1} p95 {:.1} max {:.1}",
            at(&values, 0.5),
            at(&values, 0.95),
            at(&values, 1.0)
        );
    }
}

#[test]
#[ignore = "verified local bundle, generated text, one configuration per process"]
fn measure_query_configuration() {
    let root = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let mode = std::env::var("OPENPHOTO_QUERY_MODE").unwrap();
    let threads: usize = std::env::var("OPENPHOTO_QUERY_THREADS")
        .unwrap()
        .parse()
        .unwrap();
    let reference = PathBuf::from(std::env::var_os("OPENPHOTO_QUERY_REFERENCE").unwrap());
    let plain = SessionOptions::new(false, threads).unwrap();
    let options = match mode.as_str() {
        "app" => plain,
        "streamed" => plain.with_streamed_text_weights().without_cpu_arena(),
        "streamed-arena" => plain.with_streamed_text_weights(),
        // What the app uses for typed searches.
        "search" => plain
            .with_streamed_text_weights()
            .without_cpu_arena()
            .with_held_files()
            .with_overlapped_query_load(),
        _ => panic!("unknown mode"),
    };
    let mut cold = Vec::new();
    for _ in 0..5 {
        let start = Instant::now();
        let mut session = Session::load(&root, options, environment).unwrap();
        let load = ms(start);
        session.query(QUERIES[1]).unwrap();
        cold.push(ms(start));
        println!(
            "QUERY cold loadMs {load} totalMs {} profile {}",
            ms(start),
            serde_json::to_string(session.load_profile())
                .unwrap()
                .split(",\"artifacts\"")
                .next()
                .unwrap()
        );
        let profile = serde_json::to_value(session.load_profile()).unwrap();
        println!(
            "QUERY graph {} tokenizer {}",
            profile["text_graph_ms"], profile["tokenizer_ms"]
        );
    }
    let mut session = Session::load(&root, options, environment).unwrap();
    let mut vectors = Vec::new();
    for text in QUERIES {
        vectors.push(session.query(text).unwrap());
        let warm: Vec<_> = (0..25)
            .map(|_| {
                let start = Instant::now();
                session.query(text).unwrap();
                ms(start)
            })
            .collect();
        println!(
            "QUERY warm mode {mode} threads {threads} tokens {} n {} medianMs {} p95Ms {} maxMs {}",
            session.query_token_count(text).unwrap(),
            warm.len(),
            at(&warm, 0.5),
            at(&warm, 0.95),
            at(&warm, 1.0)
        );
    }
    println!(
        "QUERY cold n {} medianMs {} maxMs {}",
        cold.len(),
        at(&cold, 0.5),
        at(&cold, 1.0)
    );
    if reference.exists() {
        let expected: Vec<Vec<f32>> =
            serde_json::from_slice(&std::fs::read(&reference).unwrap()).unwrap();
        let worst = vectors
            .iter()
            .flatten()
            .zip(expected.iter().flatten())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        println!("QUERY RESULT mode {mode} threads {threads} largestDifference {worst:e}");
        assert!(worst <= 1e-5);
    } else {
        std::fs::write(&reference, serde_json::to_vec(&vectors).unwrap()).unwrap();
        println!("QUERY RESULT reference written");
    }
}
