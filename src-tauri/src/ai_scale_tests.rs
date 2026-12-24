//! Storage and search at library scale, with generated rows only. No photos are
//! read and no model runs, so this says nothing about recognition speed.
//! Run in a release build:
//!   OPENPHOTO_SCALE_DIR=<new folder> OPENPHOTO_SCALE_COUNT=10000
use super::*;
use std::{path::Path, time::Instant};

/// Hard limit per generated database, enforced by SQLite itself.
const MAX_DATABASE_BYTES: i64 = 1 << 30;

struct Disposable(std::path::PathBuf);
impl Drop for Disposable {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// Private bytes and working set now.
#[cfg(windows)]
pub(super) fn memory() -> (usize, usize) {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    counters.cb = size;
    // SAFETY: the pseudo handle is this process, and the buffer has the given size.
    let read = unsafe {
        GetProcessMemoryInfo(
            -1isize as _,
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            size,
        )
    };
    assert_ne!(read, 0);
    (counters.PrivateUsage, counters.WorkingSetSize)
}
#[cfg(windows)]
pub(super) fn handles() -> u32 {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
    let mut count = 0;
    // SAFETY: the pseudo handle is this process, and count is a live output value.
    let read = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
    assert_ne!(read, 0);
    count
}
#[cfg(not(windows))]
pub(super) fn memory() -> (usize, usize) {
    (0, 0)
}
/// The most private memory and working set used above the start, in MiB. Search
/// maps the vector file, which counts as working set but not as private memory.
fn peak(work: impl FnOnce()) -> [f64; 2] {
    use std::sync::atomic::{AtomicBool, Ordering};
    let start = memory();
    let done = AtomicBool::new(false);
    let mib = |now: usize, before: usize| now.saturating_sub(before) as f64 / 1048576.0;
    std::thread::scope(|scope| {
        let watch = scope.spawn(|| {
            let mut most = start;
            while !done.load(Ordering::Relaxed) {
                let now = memory();
                most = (most.0.max(now.0), most.1.max(now.1));
                std::thread::sleep(Duration::from_millis(1));
            }
            most
        });
        work();
        done.store(true, Ordering::Relaxed);
        let most = watch.join().unwrap();
        [mib(most.0, start.0), mib(most.1, start.1)]
    })
}
fn open(path: &Path) -> Connection {
    let db = Connection::open(path).unwrap();
    let page: i64 = db.query_row("PRAGMA page_size", [], |r| r.get(0)).unwrap();
    db.query_row(
        &format!("PRAGMA max_page_count={}", MAX_DATABASE_BYTES / page),
        [],
        |r| r.get::<_, i64>(0),
    )
    .unwrap();
    db
}
fn random(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32 - 0.5
}
/// Unit vectors with a shared direction, so nearly every row passes the score
/// threshold. That is the slowest case for ranking.
fn vector(seed: u64) -> Vec<f32> {
    let mut state = seed.wrapping_mul(0x2545_F491_4F6C_DD1D);
    let mut values: Vec<f32> = (0..512).map(|_| random(&mut state) + 0.25).collect();
    let norm = values.iter().map(|v| v * v).sum::<f32>().sqrt();
    values.iter_mut().for_each(|v| *v /= norm);
    values
}
fn source(index: usize, changed: bool) -> Media {
    let root = format!("C:/Library-{}", index % 4);
    let path = format!(
        "{root}/Year-{}/Trip {}/IMG_{index:06}.jpg",
        index % 20,
        index % 400
    );
    let bytes = 4_000_000 + index as u64;
    let modified = 1_700_000_000 + index as i64;
    let version = format!(
        "source-v1:{bytes}:{modified}:0:{:064x}",
        index * 2 + usize::from(changed)
    );
    (root, path, modified, bytes, version)
}
fn percentile(samples: &mut [f64], at: f64) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[((samples.len() - 1) as f64 * at).round() as usize]
}

#[test]
#[ignore = "generated library-scale storage workload, disposable databases only"]
fn library_scale_storage_and_search() {
    let folder = std::path::PathBuf::from(std::env::var_os("OPENPHOTO_SCALE_DIR").unwrap());
    let count: usize = std::env::var("OPENPHOTO_SCALE_COUNT")
        .unwrap()
        .parse()
        .unwrap();
    assert!((1000..=100_000).contains(&count));
    std::fs::create_dir(&folder).expect("a new, disposable folder");
    let _cleanup = Disposable(folder.clone());
    let files: Vec<Media> = (0..count).map(|i| source(i, false)).collect();
    let roots: Vec<String> = (0..4).map(|i| format!("C:/Library-{i}")).collect();
    let ms = |start: Instant| start.elapsed().as_secs_f64() * 1000.0;

    // The queue: first indexing, reopening, a small change and picking work.
    let queue = folder.join("ai-work.sqlite");
    let mut db = open(&queue);
    initialize(&db).unwrap();
    let start = Instant::now();
    reconcile(&mut db, "w", &files, &[]).unwrap();
    let first_queue = ms(start);
    let mut steps = Vec::new();
    for _ in 0..100 {
        let start = Instant::now();
        let job = next(&db, "w").unwrap().unwrap();
        assert_eq!(job.service, "semantic");
        let mut control = Control::default();
        finish(&db, &mut control, 0, "w", &job, Ok(true)).unwrap();
        steps.push(ms(start));
    }
    db.execute("UPDATE jobs SET status='indexed'", []).unwrap();
    drop(db);
    let start = Instant::now();
    let mut db = open(&queue);
    initialize(&db).unwrap();
    reconcile(&mut db, "w", &files, &[]).unwrap();
    assert!(
        next(&db, "w").unwrap().is_none(),
        "unchanged photos queue nothing"
    );
    let reopened = ms(start);
    let mut changed = files.clone();
    for (i, file) in changed.iter_mut().enumerate().take(100) {
        *file = source(i, true);
    }
    let start = Instant::now();
    reconcile(&mut db, "w", &changed, &[]).unwrap();
    let incremental = ms(start);
    let pending: usize = db
        .query_row(
            "SELECT COUNT(*) FROM jobs WHERE status='pending'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        pending, 300,
        "only 100 edited photos return, once per service"
    );
    let start = Instant::now();
    service_progress(&db, "w", &HashMap::new()).unwrap();
    let states = states(&db, "w").unwrap();
    let (total, _) = report_counts(&states, &changed, &[]);
    let report = ms(start);
    assert_eq!((total.indexed, total.pending), (count - 100, 100));
    drop(states);
    drop(db);

    // Vectors: storage, a cold connection, then repeated searches.
    let media = folder.join("library.sqlite");
    let vectors = folder.join("ai-embeddings-gemma2.sqlite");
    let mut library = open(&media);
    library.execute_batch("CREATE TABLE media(root TEXT NOT NULL,path TEXT NOT NULL,bytes INTEGER NOT NULL,modified_unix INTEGER NOT NULL,capture_local TEXT,live_asset_id TEXT,source_version TEXT,PRIMARY KEY(root,path));").unwrap();
    let mut store = open(&vectors);
    crate::ai_embeddings::initialize(&store).unwrap();
    let key = crate::ai_gemma::key();
    let start = Instant::now();
    let tx = library.transaction().unwrap();
    let vx = store.transaction().unwrap();
    for (i, (root, path, modified, bytes, version)) in files.iter().enumerate() {
        tx.prepare_cached("INSERT INTO media VALUES(?1,?2,?3,?4,NULL,NULL,?5)")
            .unwrap()
            .execute(params![root, path, bytes, modified, version])
            .unwrap();
        let blob: Vec<u8> = vector(i as u64)
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        vx.prepare_cached("INSERT INTO semantic_embeddings(root,path,modified_unix,model_sha256,dimensions,vector) VALUES(?1,?2,?3,?4,512,?5)")
            .unwrap()
            .execute(params![root, path, modified, key, blob])
            .unwrap();
        vx.prepare_cached("INSERT INTO ai_source_versions VALUES(?1,?2,?3)")
            .unwrap()
            .execute(params![root, path, version])
            .unwrap();
    }
    tx.commit().unwrap();
    vx.commit().unwrap();
    let stored = ms(start);
    drop((library, store));
    let search = |query: usize| {
        let start = Instant::now();
        let db = open(&vectors);
        crate::search_providers::attach_current(&db, &media).unwrap();
        crate::search_providers::prepare_scope(&db, &[]).unwrap();
        let found =
            crate::search_providers::semantic_from(&db, &roots, &vector(query as u64), || false)
                .unwrap();
        (ms(start), found)
    };
    let (first_search, _) = search(count / 2);
    let mut searches = Vec::new();
    let mut found = 0;
    // Spread over the whole library, so a partial scan shows up as a miss.
    for i in 0..20 {
        let target = i * (count - 1) / 19;
        let (time, batch) = search(target);
        searches.push(time);
        found += usize::from(batch.evidence[0].path == files[target].1);
    }
    let polls = std::cell::Cell::new(0);
    let db = open(&vectors);
    crate::search_providers::attach_current(&db, &media).unwrap();
    crate::search_providers::prepare_scope(&db, &[]).unwrap();
    let stopped = std::cell::Cell::new(None);
    crate::search_providers::semantic_from(&db, &roots, &vector(1), || {
        polls.set(polls.get() + 1);
        if polls.get() < 500 {
            return false;
        }
        if stopped.get().is_none() {
            stopped.set(Some(Instant::now()));
        }
        true
    })
    .unwrap();
    let stop = ms(stopped.get().unwrap());
    // Separate passes, so that sampling does not slow down the times above.
    let reopen_memory = peak(|| {
        let mut db = open(&queue);
        initialize(&db).unwrap();
        reconcile(&mut db, "w", &changed, &[]).unwrap();
    });
    let report_memory = peak(|| {
        let db = open(&queue);
        service_progress(&db, "w", &HashMap::new()).unwrap();
        let states = super::states(&db, "w").unwrap();
        report_counts(&states, &changed, &[]);
    });
    let search_memory = peak(|| drop(search(count / 3)));
    let size = |path: &Path| path.metadata().unwrap().len() as f64 / 1048576.0;
    println!(
        "SCALE {}",
        serde_json::json!({
            "photos": count,
            "queueFirstMs": first_queue, "queueReopenMs": reopened, "queueEdit100Ms": incremental,
            "pickAndFinishMedianMs": percentile(&mut steps, 0.5), "pickAndFinishP95Ms": percentile(&mut steps, 0.95),
            "progressReportMs": report, "storeVectorsMs": stored,
            "firstSearchMs": first_search,
            "searchMedianMs": percentile(&mut searches, 0.5), "searchP95Ms": percentile(&mut searches, 0.95),
            "reopenPeakPrivateAndWorkingMiB": reopen_memory,
            "reportPeakPrivateAndWorkingMiB": report_memory,
            "searchPeakPrivateAndWorkingMiB": search_memory,
            "exactPhotoFirst": format!("{found}/20"), "searchStopMs": stop,
            "queueMiB": size(&queue), "vectorsMiB": size(&vectors), "libraryMiB": size(&media),
        })
    );
}
