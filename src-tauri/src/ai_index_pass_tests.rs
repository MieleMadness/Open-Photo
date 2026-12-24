//! A complete photo indexing pass with the real model, over generated photos and
//! a disposable database. Reopens everything between passes, as a restart does.
//!   OPENPHOTO_GEMMA_BUNDLE, OPENPHOTO_PASS_DIR=<new folder>, OPENPHOTO_PASS_COUNT
//!   OPENPHOTO_PASS_DEVICE=cpu|auto
use super::*;
use std::{path::PathBuf, time::Instant};

struct Disposable(PathBuf);
impl Drop for Disposable {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn write_photo(path: &Path, seed: u32) {
    // Runs of one shape, as a camera makes them, with a few portrait photos.
    let (width, height) = if seed % 8 == 7 {
        (960, 1280)
    } else {
        (1280, 960)
    };
    image::RgbImage::from_fn(width, height, |x, y| {
        let wave = |scale: u32| (((x * scale + seed * 37) ^ (y * 3 + seed * 11)) % 256) as u8;
        image::Rgb([wave(1), wave(2), ((x + y) / 9 + seed * 53) as u8])
    })
    .save_with_format(path, image::ImageFormat::Jpeg)
    .unwrap();
}

#[test]
#[ignore = "verified local bundle, generated photos and a disposable database only"]
fn indexing_passes_encode_only_new_photos_across_restarts() {
    let folder = PathBuf::from(std::env::var_os("OPENPHOTO_PASS_DIR").unwrap());
    let bundle = PathBuf::from(std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap());
    let count: u32 = std::env::var("OPENPHOTO_PASS_COUNT")
        .unwrap()
        .parse()
        .unwrap();
    let device = std::env::var("OPENPHOTO_PASS_DEVICE").unwrap();
    // At most 500 photos of about 1 MB each.
    assert!((5..=500).contains(&count));
    std::fs::create_dir(&folder).expect("a new, disposable folder");
    let _cleanup = Disposable(folder.clone());
    let photos = folder.join("photos");
    std::fs::create_dir(&photos).unwrap();
    for i in 0..count {
        write_photo(&photos.join(format!("{i:04}.jpg")), i);
    }
    let root = photos.to_str().unwrap().to_owned();
    let (fence, _) = crate::ai_index::test_generation_fence();
    let pass = |label: &str, limit: usize| {
        let start = Instant::now();
        let session = crate::ai_gemma::GemmaSession::new(&bundle, Some(&device)).unwrap();
        let db = Connection::open(folder.join("vectors.sqlite")).unwrap();
        initialize(&db).unwrap();
        let mut worker = IndexWorker {
            db,
            key: session.model_key(),
            session,
            encoded: 0,
        };
        let load = start.elapsed();
        let start = Instant::now();
        let mut files: Vec<_> = std::fs::read_dir(&photos)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();
        for file in files.iter().take(limit) {
            let meta = file.metadata().unwrap();
            let done = worker
                .process(
                    &root,
                    file.to_str().unwrap(),
                    modified_unix(file).unwrap(),
                    meta.len(),
                    &fence,
                )
                .unwrap();
            assert!(done, "{file:?}");
        }
        println!(
            "PASS {label}: {} photos, {} encoded, load {load:?}, work {:?}",
            files.len().min(limit),
            worker.encoded,
            start.elapsed()
        );
        worker.encoded
    };
    let half = count as usize / 2;
    assert_eq!(pass("first half, then closed", half), half);
    // Continue after the interruption: finished photos are not repeated.
    assert_eq!(pass("continued", usize::MAX), count as usize - half);
    assert_eq!(pass("restart, nothing changed", usize::MAX), 0);

    let name = |i: u32| photos.join(format!("{i:04}.jpg"));
    let album = photos.join("moved-0000.jpg");
    std::fs::rename(name(0), &album).unwrap();
    std::fs::copy(name(1), photos.join("copy-0001.jpg")).unwrap();
    std::fs::File::options()
        .write(true)
        .open(name(2))
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(90_000))
        .unwrap();
    std::fs::remove_file(name(3)).unwrap();
    assert_eq!(pass("moved, copied, new timestamp, deleted", usize::MAX), 0);

    write_photo(&name(4), 9_000);
    write_photo(&photos.join("new.jpg"), 9_001);
    assert_eq!(pass("one edited, one added", usize::MAX), 2);

    let db = Connection::open(folder.join("vectors.sqlite")).unwrap();
    let vector = |path: &Path| -> Vec<u8> {
        db.query_row(
            "SELECT vector FROM semantic_embeddings WHERE path=?1",
            [path.to_str().unwrap()],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(vector(&name(0)), vector(&album));
    assert_eq!(vector(&name(1)), vector(&photos.join("copy-0001.jpg")));
    assert_ne!(vector(&name(1)), vector(&name(4)));
    // A new model never uses vectors from the old one.
    db.execute("UPDATE semantic_embeddings SET model_sha256='older'", [])
        .unwrap();
    drop(db);
    assert_eq!(pass("after a model change, first two", 2), 2);
}
