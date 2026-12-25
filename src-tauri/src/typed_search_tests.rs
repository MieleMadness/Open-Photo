//! What a typed search waits for after the app receives it: admission, the real
//! query model and every content lookup, over generated rows in disposable files.
//!   OPENPHOTO_AI_BUNDLE_DIRECTORY, OPENPHOTO_TYPED_DIR=<new folder>, OPENPHOTO_TYPED_COUNT
use super::*;
use miele_photo_ai_native::Checkpoint;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Hard limit per generated database, enforced by SQLite itself.
const MAX_DATABASE_BYTES: i64 = 1 << 30;
const QUERIES: [&str; 5] = [
    "beach",
    "a red photograph",
    "children playing football in the park at sunset",
    "Grand-mère qui prépare un gâteau d'anniversaire 日本 🎂",
    "an old family photograph of six people sitting around a long wooden table in a garden, with paper lanterns in the trees, two dogs under the table, a white house behind them and a child in a blue coat holding a birthday cake with candles",
];

struct Disposable(PathBuf);
impl Drop for Disposable {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn ms(start: Instant) -> f64 {
    (start.elapsed().as_secs_f64() * 10_000.0).round() / 10.0
}
/// Nearest rank, so that the 95th percentile is never rounded down.
fn percentile(samples: &[f64], at: f64) -> f64 {
    let mut samples = samples.to_vec();
    samples.sort_by(f64::total_cmp);
    samples[((samples.len() as f64 * at).ceil() as usize).max(1) - 1]
}
fn unit(seed: usize, size: usize) -> Vec<u8> {
    let mut state = (seed as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let values: Vec<f32> = (0..size)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / (1u64 << 23) as f32 - 1.0
        })
        .collect();
    let norm = values.iter().map(|v| v * v).sum::<f32>().sqrt();
    values
        .iter()
        .flat_map(|v| (v / norm).to_le_bytes())
        .collect()
}
struct Library(PathBuf);
impl Library {
    fn open(&self, name: &str) -> Connection {
        let db = Connection::open(self.0.join(name)).unwrap();
        db.execute_batch(&format!(
            "PRAGMA journal_mode=WAL; PRAGMA max_page_count={};",
            MAX_DATABASE_BYTES / 4096
        ))
        .unwrap();
        db
    }
    /// A new connection for every provider, as in the app.
    fn scoped(&self, name: &str) -> Connection {
        let db = self.open(name);
        attach_current(&db, &self.0.join("media.sqlite")).unwrap();
        prepare_scope(&db, &[]).unwrap();
        db
    }
    /// Text for every photo, two faces, one vector, and one video in a hundred.
    fn fill(&self, count: usize) {
        const VERSIONS: &str = "CREATE TABLE IF NOT EXISTS ai_source_versions(root TEXT,path TEXT,version TEXT,PRIMARY KEY(root,path));";
        let mut media = self.open("media.sqlite");
        media.execute_batch("CREATE TABLE media(root TEXT NOT NULL,path TEXT NOT NULL,bytes INTEGER NOT NULL,modified_unix INTEGER NOT NULL,source_version TEXT,PRIMARY KEY(root,path));").unwrap();
        let mut text = self.open("text.sqlite");
        text.execute_batch(&format!("{VERSIONS} CREATE TABLE ocr_index(root TEXT,path TEXT,modified_unix INTEGER,text TEXT,recognizer_key TEXT,PRIMARY KEY(root,path));")).unwrap();
        let mut people = self.open("people.sqlite");
        people.execute_batch(&format!("{VERSIONS} CREATE TABLE face_embeddings(root TEXT,path TEXT,modified_unix INTEGER,vector BLOB,embedder_key TEXT,dimensions INTEGER,face_index INTEGER,PRIMARY KEY(root,path,face_index));CREATE TABLE people(id TEXT PRIMARY KEY,name TEXT);CREATE TABLE person_faces(face_key TEXT PRIMARY KEY,person_id TEXT);")).unwrap();
        let mut photos = self.open("photos.sqlite");
        crate::ai_embeddings::initialize(&photos).unwrap();
        crate::video_semantic::initialize(&photos).unwrap();
        let people_key = format!(
            "sface-2021dec:{}:{}",
            crate::image_decode::POLICY,
            crate::ai_models::SUPPORTED_SFACE_SHA256
        );
        let words = ["street", "market", "beach", "ticket", "station", "museum"];
        let (m, t, f, p) = (
            media.transaction().unwrap(),
            text.transaction().unwrap(),
            people.transaction().unwrap(),
            photos.transaction().unwrap(),
        );
        let version = "INSERT INTO ai_source_versions VALUES('r',?1,'v')";
        for i in 0..count {
            let path = format!("r/{i:06}.jpg");
            m.prepare_cached("INSERT INTO media VALUES('r',?1,1,10,'v')")
                .unwrap()
                .execute([&path])
                .unwrap();
            for tx in [&t, &f, &p] {
                tx.prepare_cached(version)
                    .unwrap()
                    .execute([&path])
                    .unwrap();
            }
            let line: Vec<_> = (0..30).map(|n| words[(i + n * 7) % words.len()]).collect();
            t.prepare_cached("INSERT INTO ocr_index VALUES('r',?1,10,?2,?3)")
                .unwrap()
                .execute(params![
                    path,
                    line.join(" "),
                    crate::ai_models::ocr_recognizer_key()
                ])
                .unwrap();
            for face in 0..2 {
                f.prepare_cached("INSERT INTO face_embeddings VALUES('r',?1,10,?2,?3,128,?4)")
                    .unwrap()
                    .execute(params![path, unit(i * 2 + face, 128), people_key, face])
                    .unwrap();
            }
            p.prepare_cached("INSERT INTO semantic_embeddings(root,path,modified_unix,model_sha256,dimensions,vector) VALUES('r',?1,10,?2,512,?3)")
                .unwrap()
                .execute(params![path, crate::ai_gemma::key(), unit(i, 512)])
                .unwrap();
            if i % 100 == 0 {
                let video = format!("r/{i:06}.mp4");
                m.execute("INSERT INTO media VALUES('r',?1,0,10,'v')", [&video])
                    .unwrap();
                p.execute(version, [&video]).unwrap();
                for frame in 0..50 {
                    p.prepare_cached("INSERT INTO video_frames VALUES('r',?1,10,0,?2,?3,?4)")
                        .unwrap()
                        .execute(params![
                            video,
                            crate::video_semantic::key(),
                            f64::from(frame),
                            unit(i * 50 + frame as usize, 512)
                        ])
                        .unwrap();
                }
                p.execute(
                    "INSERT INTO video_index_state VALUES('r',?1,10,0,?2)",
                    params![video, crate::video_semantic::key()],
                )
                .unwrap();
            }
        }
        f.execute("INSERT INTO people VALUES('p','Beach Example')", [])
            .unwrap();
        f.execute(
            "INSERT INTO person_faces VALUES(?1,'p')",
            [crate::ai_faces::face_key(&people_key, &unit(7, 128))],
        )
        .unwrap();
        for tx in [m, t, f, p] {
            tx.commit().unwrap();
        }
    }
    /// The steps of `search_workspace_evidence`: total, query model, lookups.
    fn typed(&self, query: &str) -> ([f64; 3], Vec<f32>) {
        let roots = ["r".to_owned()];
        let start = Instant::now();
        let permits = tauri::async_runtime::block_on(crate::ai_work_gate::foreground(
            Default::default(),
            || false,
        ))
        .unwrap();
        let step = Instant::now();
        ocr_from(
            &self.scoped("text.sqlite"),
            &roots,
            &search::terms(query),
            || false,
        )
        .unwrap();
        people_from(&self.scoped("people.sqlite"), &roots, query, || false).unwrap();
        let mut lookups = ms(step);
        let step = Instant::now();
        let vector = crate::ai_text::run_semantic_text_checked(query, Some("cpu"), |_| Ok(()))
            .unwrap()
            .values;
        let model = ms(step);
        let step = Instant::now();
        let db = self.scoped("photos.sqlite");
        semantic_from(&db, &roots, &vector, || false).unwrap();
        video_semantic_from(&db, &roots, &vector, || false).unwrap();
        lookups += ms(step);
        drop(permits);
        ([ms(start), model, lookups], vector)
    }
}
fn writable(path: &Path) -> bool {
    // Opening changes nothing, and nothing is written.
    std::fs::OpenOptions::new().write(true).open(path).is_ok()
}

#[test]
#[ignore = "verified local bundle, generated rows and disposable databases only"]
fn typed_search_end_to_end_latency_and_kept_model_safety() {
    let bundle = PathBuf::from(std::env::var_os("OPENPHOTO_AI_BUNDLE_DIRECTORY").unwrap());
    let folder = PathBuf::from(std::env::var_os("OPENPHOTO_TYPED_DIR").unwrap());
    let count: usize = std::env::var("OPENPHOTO_TYPED_COUNT")
        .unwrap()
        .parse()
        .unwrap();
    assert!((1000..=100_000).contains(&count));
    let weights = bundle.join("gemma2/onnx/model_quantized.onnx_data");
    assert!(weights.is_file());
    crate::ai_models::configure_bundled_directory(bundle);
    std::fs::create_dir(&folder).expect("a new, disposable folder");
    let _cleanup = Disposable(folder.clone());
    let library = Library(folder);
    library.fill(count);

    let release = crate::ai_text::release_query_model;
    let mut fresh = Vec::new();
    let mut cold = Vec::new();
    for i in 0..20 {
        release();
        let (times, vector) = library.typed(QUERIES[i % 5]);
        cold.push(times);
        if i < 5 {
            fresh.push(vector);
        }
    }
    let mut warm = Vec::new();
    for i in 0..200 {
        let (times, vector) = library.typed(QUERIES[i % 5]);
        warm.push(times);
        assert_eq!(vector, fresh[i % 5], "a kept model gives the same values");
    }
    // The model starts to load with the first character, and the search is sent
    // 400 ms after the last one. Pasted text has only that head start. A short
    // word adds about 600 ms of typing, and two words about 1,100 ms.
    let prepared = |head_start: u64| -> Vec<[f64; 3]> {
        (0..20)
            .map(|i| {
                release();
                let loading = std::thread::spawn(|| {
                    tauri::async_runtime::block_on(crate::search::prepare_workspace_search(Some(
                        "cpu".into(),
                    )))
                });
                std::thread::sleep(Duration::from_millis(head_start));
                let times = library.typed(QUERIES[i % 5]).0;
                loading.join().unwrap().unwrap();
                times
            })
            .collect()
    };
    let (pasted, word, words) = (prepared(400), prepared(1000), prepared(1500));

    // Nothing can change the verified files while the model is kept.
    assert!(!writable(&weights));
    // A search cancelled at any step returns no result, and the next one is right.
    for stop in [Checkpoint::Query, Checkpoint::QueryFinished] {
        let result = crate::ai_text::run_semantic_text_checked(QUERIES[1], Some("cpu"), |point| {
            if point == stop {
                Err("cancelled".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(result.err().unwrap(), "cancelled");
        assert!(!writable(&weights), "still kept after {stop:?}");
        assert_eq!(library.typed(QUERIES[1]).1, fresh[1]);
    }
    release();
    assert!(writable(&weights));
    let result = crate::ai_text::run_semantic_text_checked(QUERIES[1], Some("cpu"), |point| {
        if point == Checkpoint::LoadText {
            Err("cancelled".into())
        } else {
            Ok(())
        }
    });
    assert_eq!(result.err().unwrap(), "cancelled");
    assert!(writable(&weights), "a cancelled load keeps nothing");
    // Another foreground model never shares memory with the kept one.
    library.typed(QUERIES[1]);
    assert!(!writable(&weights));
    let seen = weights.clone();
    tauri::async_runtime::block_on(crate::ai_work_gate::direct(move || {
        assert!(writable(&seen));
        Ok(())
    }))
    .unwrap();

    let summary = |rows: &[[f64; 3]]| {
        let part = |at: usize| {
            let values: Vec<_> = rows.iter().map(|row| row[at]).collect();
            [0.5, 0.95, 1.0].map(|p| percentile(&values, p))
        };
        serde_json::json!({ "samples": rows.len(), "totalMs": part(0), "modelMs": part(1), "lookupsMs": part(2) })
    };
    println!(
        "RESULT {}",
        serde_json::json!({ "photos": count, "medianP95Max": true,
            "cold": summary(&cold), "warm": summary(&warm), "firstAfterPaste": summary(&pasted), "firstAfterOneWord": summary(&word), "firstAfterTwoWords": summary(&words) })
    );
}
