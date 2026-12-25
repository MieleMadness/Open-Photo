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
/// The folder and the journal mode. The app uses SQLite's default, DELETE.
struct Library(PathBuf, &'static str);
type Found = Vec<(String, String, f32)>;
impl Library {
    fn open(&self, name: &str) -> Connection {
        let db = Connection::open(self.0.join(name)).unwrap();
        db.execute_batch(&format!(
            "PRAGMA busy_timeout=5000; PRAGMA journal_mode={}; PRAGMA max_page_count={};",
            self.1,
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
    /// The steps of `search_workspace_evidence`: total, query model, lookups and
    /// admission. The first lookups run beside the query model.
    fn typed(&self, query: &str) -> ([f64; 4], Vec<f32>) {
        let (times, vector, _) = self.found(query);
        (times, vector)
    }
    fn found(&self, query: &str) -> ([f64; 4], Vec<f32>, Found) {
        let roots = ["r".to_owned()];
        let start = Instant::now();
        let permits = tauri::async_runtime::block_on(crate::ai_work_gate::foreground(
            Default::default(),
            || false,
        ))
        .unwrap();
        let waited = ms(start);
        let read = |ready: &dyn Fn() -> bool| {
            let step = Instant::now();
            let reading = crate::ai_work_gate::saved_results(|| false);
            let text = ocr_from(
                &self.scoped("text.sqlite"),
                &roots,
                &search::terms(query),
                || false,
            )
            .unwrap();
            let people =
                people_from(&self.scoped("people.sqlite"), &roots, query, || false).unwrap();
            drop(reading);
            let spent = ms(step);
            let index = (!ready()).then(|| {
                let reading = || crate::ai_work_gate::saved_results(ready);
                let db = self.scoped("photos.sqlite");
                map_vectors(&db, ready, reading).unwrap();
                db
            });
            (text, people, index, spent)
        };
        let encode = || {
            let step = Instant::now();
            let vector = crate::ai_text::run_semantic_text_checked(query, Some("cpu"), |_| Ok(()))
                .unwrap()
                .values;
            (vector, ms(step))
        };
        let ((text, people, index, mut lookups), (vector, model)) =
            search::beside_query(read, encode);
        let step = Instant::now();
        let reading = crate::ai_work_gate::saved_results(|| false);
        let db = index.unwrap_or_else(|| self.scoped("photos.sqlite"));
        let photos = semantic_from(&db, &roots, &vector, || false).unwrap();
        let videos = video_semantic_from(&db, &roots, &vector, || false).unwrap();
        drop(reading);
        lookups += ms(step);
        drop(permits);
        let times = [ms(start), model, lookups, waited];
        let found = [text, people, photos, videos]
            .into_iter()
            .flat_map(|batch| batch.evidence)
            .map(|item| (item.root, item.path, item.score))
            .collect();
        (times, vector, found)
    }
}
fn writable(path: &Path) -> bool {
    // Opening changes nothing, and nothing is written.
    std::fs::OpenOptions::new().write(true).open(path).is_ok()
}

/// An index that was opened early gives the same results, also for a photo that
/// was recognized meanwhile, and blocks no writer.
#[test]
fn an_index_prepared_before_the_query_shows_later_results() {
    let folder =
        std::env::temp_dir().join(format!("openphoto-prepared-{}", crate::video_project::id()));
    std::fs::create_dir(&folder).unwrap();
    let _cleanup = Disposable(folder.clone());
    let library = Library(folder, "DELETE");
    library.fill(20);
    let roots = ["r".to_owned()];
    let query = vec![1.0_f32; 512];
    let blob: Vec<u8> = query.iter().flat_map(|v| v.to_le_bytes()).collect();
    let find = |db: &Connection| -> Vec<_> {
        let photos = semantic_from(db, &roots, &query, || false).unwrap();
        let videos = video_semantic_from(db, &roots, &query, || false).unwrap();
        let all = photos.evidence.into_iter().chain(videos.evidence);
        all.map(|item| (item.path, item.score, item.timestamp_seconds))
            .collect()
    };
    // Prepared completely, and stopped before the first row.
    for (stop, path) in [(false, "r/000003.jpg"), (true, "r/000004.jpg")] {
        let prepared = library.scoped("photos.sqlite");
        let batches = std::cell::Cell::new(0);
        let reading = || {
            batches.set(batches.get() + 1);
            Some(())
        };
        map_vectors(&prepared, || stop, reading).unwrap();
        // One batch for each table, or stopped in the first one.
        assert_eq!(batches.get(), if stop { 1 } else { 2 });
        let start = Instant::now();
        library
            .open("photos.sqlite")
            .execute(
                "UPDATE semantic_embeddings SET vector=?1 WHERE path=?2",
                params![blob, path],
            )
            .unwrap();
        assert!(start.elapsed() < Duration::from_secs(2), "no SQLite wait");
        let found = find(&prepared);
        assert!(found
            .iter()
            .any(|(at, score, _)| at == path && *score > 0.9));
        assert_eq!(found, find(&library.scoped("photos.sqlite")));
    }
}

/// Recognition verifies the whole source while its result is staged. Searches go
/// on meanwhile, see the old result, and only the short commit waits for them.
#[test]
fn a_staged_result_blocks_no_search_and_its_commit_waits_and_checks_again() {
    let folder =
        std::env::temp_dir().join(format!("openphoto-staged-{}", crate::video_project::id()));
    std::fs::create_dir(&folder).unwrap();
    let _cleanup = Disposable(folder.clone());
    let library = Library(folder.clone(), "DELETE");
    library.fill(20);
    let query = vec![1.0_f32; 512];
    let blob: Vec<u8> = query.iter().flat_map(|v| v.to_le_bytes()).collect();
    let search = || {
        let db = library.scoped("photos.sqlite");
        let found = semantic_from(&db, &["r".to_owned()], &query, || false).unwrap();
        found.evidence.iter().any(|item| item.score > 0.9)
    };
    let writer = library.open("photos.sqlite");
    let staged = writer.unchecked_transaction().unwrap();
    staged
        .execute(
            "UPDATE semantic_embeddings SET vector=?1 WHERE path='r/000003.jpg'",
            [&blob],
        )
        .unwrap();
    let start = Instant::now();
    assert!(!search(), "not committed yet");
    assert!(start.elapsed() < Duration::from_secs(2), "no SQLite wait");

    let root = folder.to_str().unwrap().to_owned();
    let source = folder.join("source.jpg");
    std::fs::write(&source, b"generated").unwrap();
    let path = source.to_str().unwrap().to_owned();
    let version = crate::source_version::capture(&root, &path).unwrap();
    let slot =
        |cancelled: bool| crate::ai_index::commit_slot(&root, &path, &version, move || cancelled);
    assert!(slot(true).unwrap().is_none(), "Pause commits nothing");
    let reading = crate::ai_work_gate::saved_results(|| false).unwrap();
    std::thread::scope(|scope| {
        let changed = scope.spawn(|| slot(false).map(|slot| slot.is_some()));
        std::thread::sleep(Duration::from_millis(50));
        assert!(!changed.is_finished(), "the commit waits for the search");
        std::fs::write(&source, b"edited while waiting").unwrap();
        drop(reading);
        assert!(changed.join().unwrap().unwrap_err().contains("changed"));
    });
    staged.commit().unwrap();
    assert!(search());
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
    let library = Library(folder, "WAL");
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
    let prepared = |head_start: u64| -> Vec<[f64; 4]> {
        (0..20)
            .map(|i| {
                release();
                let loading = std::thread::spawn(|| {
                    tauri::async_runtime::block_on(crate::search::prepare_workspace_search(Some(
                        "cpu".into(),
                    )))
                });
                std::thread::sleep(Duration::from_millis(head_start));
                let (times, vector) = library.typed(QUERIES[i % 5]);
                loading.join().unwrap().unwrap();
                assert_eq!(vector, fresh[i % 5], "also after an interrupted warm-up");
                times
            })
            .collect()
    };
    let (pasted, word, words) = (prepared(400), prepared(1000), prepared(1500));

    // A warm-up that is stopped inside the graph ends early, and the session
    // still gives the same values.
    release();
    let warm_up = |limit: Duration| {
        let root = crate::ai_models::gemma_bundle_directory().unwrap();
        let mut session =
            crate::ai_gemma::GemmaSession::new_query_checked(&root, Some("cpu"), |_| Ok(()))
                .unwrap();
        let start = Instant::now();
        session.warm_up(&|| start.elapsed() >= limit).unwrap();
        let spent = ms(start);
        assert_eq!(
            session.query_checked(QUERIES[1], |_| Ok(())).unwrap(),
            fresh[1]
        );
        spent
    };
    let (whole, stopped) = (
        warm_up(Duration::from_secs(60)),
        warm_up(Duration::from_millis(20)),
    );
    assert!(
        stopped >= 20.0 && stopped < whole * 0.75,
        "{stopped} of {whole} ms"
    );

    library.typed(QUERIES[1]);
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

    let summary = |rows: &[[f64; 4]]| {
        let part = |at: usize| {
            let values: Vec<_> = rows.iter().map(|row| row[at]).collect();
            [0.5, 0.95, 1.0].map(|p| percentile(&values, p))
        };
        serde_json::json!({ "samples": rows.len(), "totalMs": part(0), "modelMs": part(1), "lookupsMs": part(2), "waitMs": part(3) })
    };
    println!(
        "RESULT {}",
        serde_json::json!({ "photos": count, "medianP95Max": true,
            "cold": summary(&cold), "warm": summary(&warm), "firstAfterPaste": summary(&pasted), "firstAfterOneWord": summary(&word), "firstAfterTwoWords": summary(&words) })
    );
}

/// A generated photo of about 12 megapixels. Every seed looks different.
fn photo(seed: u32) -> Vec<u8> {
    let mix = seed.wrapping_mul(2_654_435_761);
    let image = image::RgbImage::from_fn(4000, 3000, |x, y| {
        let block = ((x / 500 + y / 500 + seed) % 5 * 24) as u8;
        image::Rgb(std::array::from_fn(|c| {
            ((mix >> (8 * c + 8) & 127) as u8) + block + (x / 160) as u8
        }))
    });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85)
        .encode_image(&image)
        .unwrap();
    jpeg
}
struct Recognized {
    path: String,
    modified: i64,
    bytes: u64,
}
/// Recognizes photos as the background worker does, until the fence is cancelled.
fn recognize(
    library: &Library,
    photos: &[Recognized],
    root: &str,
    device: &str,
    fence: &crate::ai_index::GenerationFence,
    costs: &std::sync::Mutex<Vec<f64>>,
) {
    let _resident = crate::ai_work_gate::retained(|| fence.cancelled()).unwrap();
    let startup = crate::ai_work_gate::background(|| fence.cancelled()).unwrap();
    let mut worker =
        crate::ai_embeddings::IndexWorker::for_test(library.open("photos.sqlite"), device, fence)
            .unwrap();
    drop(startup);
    let forget = library.open("photos.sqlite");
    for i in 0.. {
        if i % photos.len() == 0 {
            // Every photo needs the model again.
            forget
                .execute("DELETE FROM semantic_embeddings WHERE root=?1", [root])
                .unwrap();
        }
        let photo = &photos[i % photos.len()];
        let Some(_permit) = crate::ai_work_gate::background(|| fence.cancelled()) else {
            return;
        };
        let start = Instant::now();
        let saved = worker.process(root, &photo.path, photo.modified, photo.bytes, fence);
        if fence.cancelled() {
            return;
        }
        assert!(saved.unwrap(), "a search must not stop or repeat a photo");
        costs.lock().unwrap().push(ms(start));
        drop(_permit);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Typed searches while the real photo model works in the background.
///   As above, and OPENPHOTO_TYPED_DEVICE=cpu|auto, OPENPHOTO_TYPED_SEARCHES (4 to 200)
#[test]
#[ignore = "verified local bundle, generated photos and disposable databases only"]
fn typed_search_while_photos_are_recognized() {
    let setting = |name: &str| std::env::var(name).unwrap();
    let folder = PathBuf::from(setting("OPENPHOTO_TYPED_DIR"));
    let count: usize = setting("OPENPHOTO_TYPED_COUNT").parse().unwrap();
    let searches: usize = setting("OPENPHOTO_TYPED_SEARCHES").parse().unwrap();
    let device = setting("OPENPHOTO_TYPED_DEVICE");
    assert!((1000..=100_000).contains(&count) && (4..=200).contains(&searches));
    crate::ai_models::configure_bundled_directory(setting("OPENPHOTO_AI_BUNDLE_DIRECTORY").into());
    std::fs::create_dir(&folder).expect("a new, disposable folder");
    let _cleanup = Disposable(folder.clone());
    let library = Library(folder.clone(), "DELETE");
    library.fill(count);

    // Photos of another library, which the searches below must never return.
    let root = folder.join("photos");
    std::fs::create_dir(&root).unwrap();
    let root = root.to_str().unwrap().to_owned();
    let photos: Vec<Recognized> = (0..16)
        .map(|i| {
            let path = Path::new(&root).join(format!("{i:02}.jpg"));
            std::fs::write(&path, photo(i)).unwrap();
            let meta = path.metadata().unwrap();
            let modified = meta
                .modified()
                .unwrap()
                .duration_since(std::time::UNIX_EPOCH);
            Recognized {
                path: path.to_str().unwrap().to_owned(),
                modified: modified.unwrap().as_secs() as i64,
                bytes: meta.len(),
            }
        })
        .collect();

    // Results with nothing else running. Some photos match each text exactly.
    let mut expected = Vec::new();
    for (i, query) in QUERIES.iter().enumerate() {
        let vector = library.typed(query).1;
        let blob: Vec<u8> = vector.iter().flat_map(|v| v.to_le_bytes()).collect();
        for copy in 0..3 {
            let path = format!("r/{:06}.jpg", i * 10 + copy);
            library
                .open("photos.sqlite")
                .execute(
                    "UPDATE semantic_embeddings SET vector=?1 WHERE path=?2",
                    params![blob, path],
                )
                .unwrap();
        }
    }
    for query in QUERIES {
        let (_, vector, found) = library.found(query);
        assert!(found.len() >= 3 && found.iter().all(|(from, ..)| from == "r"));
        expected.push((vector, found));
    }

    let (fence, stop) = crate::ai_index::test_generation_fence();
    let costs = std::sync::Mutex::new(Vec::new());
    let wait_for = |photos: usize| {
        let end = Instant::now() + Duration::from_secs(300);
        while costs.lock().unwrap().len() < photos {
            assert!(Instant::now() < end, "recognition is stuck");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let release = crate::ai_text::release_query_model;
    let (mut warm, mut cold, mut cancels) = (Vec::new(), Vec::new(), Vec::new());
    let (mut quiet, mut busy, mut stopped) = (Vec::new(), Vec::new(), 0.0);
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| recognize(&library, &photos, &root, &device, &fence, &costs));
        // The first photo also prepares the model, so it is not counted.
        wait_for(4);
        quiet = costs.lock().unwrap()[1..].to_vec();
        costs.lock().unwrap().clear();
        let pause =
            |i: usize| std::thread::sleep(Duration::from_millis(200 + i as u64 * 397 % 1300));
        for i in 0..searches / 4 {
            pause(i);
            release();
            let (times, vector, found) = library.found(QUERIES[i % 5]);
            assert_eq!((vector, found), expected[i % 5]);
            cold.push(times);
        }
        for i in 0..searches {
            pause(i);
            let (times, vector, found) = library.found(QUERIES[i % 5]);
            assert_eq!((vector, found), expected[i % 5]);
            warm.push(times);
        }
        busy = costs.lock().unwrap().clone();
        // Cancelled 100 ms after it was sent, wherever it is by then.
        for i in 0..8 {
            pause(i);
            if i % 2 == 0 {
                release();
            }
            let sent = Instant::now();
            let late = || sent.elapsed() >= Duration::from_millis(100);
            let permits = tauri::async_runtime::block_on(crate::ai_work_gate::foreground(
                Default::default(),
                late,
            ));
            if permits.is_some() {
                while !late() {
                    let read = |_: &dyn Fn() -> bool| {
                        let Some(_reading) = crate::ai_work_gate::saved_results(late) else {
                            return;
                        };
                        let (roots, query) = (["r".to_owned()], QUERIES[4]);
                        let db = library.scoped("text.sqlite");
                        ocr_from(&db, &roots, &search::terms(query), late).unwrap();
                        let db = library.scoped("people.sqlite");
                        people_from(&db, &roots, query, late).unwrap();
                    };
                    let encode = || {
                        crate::ai_text::run_semantic_text_checked(QUERIES[4], Some("cpu"), |_| {
                            if late() {
                                Err("cancelled".into())
                            } else {
                                Ok(())
                            }
                        })
                    };
                    let ((), result) = search::beside_query(read, encode);
                    assert!(result.is_ok() || late());
                }
            }
            cancels.push(ms(sent) - 100.0);
        }
        let start = Instant::now();
        stop();
        worker.join().unwrap();
        stopped = ms(start);
    });
    // What was recognized beside searches equals what is recognized alone.
    let saved: Vec<u8> = library
        .open("photos.sqlite")
        .query_row(
            "SELECT vector FROM semantic_embeddings WHERE root=?1 ORDER BY path LIMIT 1",
            [&root],
            |r| r.get(0),
        )
        .unwrap();
    let mut session = crate::ai_inference::semantic_image_session(Some(&device)).unwrap();
    let alone = session
        .image(crate::image_decode::decode(Path::new(&photos[0].path)).unwrap())
        .unwrap();
    let saved = crate::ai_embeddings::decode_f32(&saved).unwrap();
    let difference = saved
        .iter()
        .zip(&alone)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    let spread = |values: &[f64]| [0.5, 0.95, 1.0].map(|p| percentile(values, p));
    let summary = |rows: &[[f64; 4]]| {
        let part = |of: fn(&[f64; 4]) -> f64| spread(&rows.iter().map(of).collect::<Vec<_>>());
        serde_json::json!({ "samples": rows.len(), "totalMs": part(|r| r[0]), "waitMs": part(|r| r[3]),
            "modelMs": part(|r| r[1]), "lookupsMs": part(|r| r[2]) })
    };
    println!(
        "RESULT {}",
        serde_json::json!({ "photos": count, "device": session.device(), "medianP95Max": true,
            "warm": summary(&warm), "cold": summary(&cold), "cancelMs": spread(&cancels), "stopMs": stopped,
            "photoMsQuiet": spread(&quiet), "photoMsWithSearches": spread(&busy), "photosWithSearches": busy.len(),
            "largestDifference": difference })
    );
    assert!(difference <= if session.device() == "cpu" { 0.0 } else { 1e-5 });
}
