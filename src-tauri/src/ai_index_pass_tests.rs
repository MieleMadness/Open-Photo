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
/// The most photos one run may use, about 1 MB each.
const MAX_PHOTOS: u32 = 500;
const EDITED_SEED: u32 = 9_000;
const ADDED_SEED: u32 = 9_001;

/// Distinct for every seed below 65,536. The color terms repeat after 256 seeds,
/// so each further group of 256 also shifts the pattern and the blue level.
fn photo(width: u32, height: u32, seed: u32) -> image::RgbImage {
    let group = seed / 256;
    image::RgbImage::from_fn(width, height, |x, y| {
        let wave =
            |scale: u32| (((x * scale + seed * 37) ^ (y * 3 + seed * 11 + group * 75)) % 256) as u8;
        image::Rgb([
            wave(1),
            wave(2),
            ((x + y) / 9 + seed * 53 + group * 29) as u8,
        ])
    })
}
fn write_photo(path: &Path, seed: u32) {
    // Runs of one shape, as a camera makes them, with a few portrait photos.
    let (width, height) = if seed % 8 == 7 {
        (960, 1280)
    } else {
        (1280, 960)
    };
    photo(width, height, seed)
        .save_with_format(path, image::ImageFormat::Jpeg)
        .unwrap();
}

/// The app reuses a result when the SHA-256 of the file is the same, so photos
/// that must be encoded need different content. This compares decoded pixels,
/// which also rules out photos that only differ in their file bytes.
#[test]
fn generated_photos_are_all_visibly_different() {
    const SIDE: u32 = 32;
    let decoded = |image: image::RgbImage| {
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image.write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
        image::load_from_memory(jpeg.get_ref()).unwrap().to_rgb8()
    };
    let sample = |seed| decoded(photo(SIDE, SIDE, seed));
    // JPEG blocks are independent, so a small photo is exactly the corner of the
    // full one. Different corners therefore prove different full photos.
    for (width, height, seed) in [(1280, 960, 256), (960, 1280, 263)] {
        let full = decoded(photo(width, height, seed));
        let corner = image::imageops::crop_imm(&full, 0, 0, SIDE, SIDE).to_image();
        assert!(corner == sample(seed), "the sample is not the corner");
    }
    let samples: Vec<_> = (0..MAX_PHOTOS)
        .chain([EDITED_SEED, ADDED_SEED])
        .map(|seed| (seed, sample(seed)))
        .collect();
    let (mut repeats, mut nearest) = (0, (f64::MAX, 0, 0));
    for (i, (a, first)) in samples.iter().enumerate() {
        for (b, second) in &samples[i + 1..] {
            let total: u32 = first
                .as_raw()
                .iter()
                .zip(second.as_raw())
                .map(|(a, b)| u32::from(a.abs_diff(*b)))
                .sum();
            repeats += usize::from(total == 0);
            let mean = f64::from(total) / first.as_raw().len() as f64;
            if mean < nearest.0 {
                nearest = (mean, *a, *b);
            }
        }
    }
    println!("nearest photos {nearest:?}, identical pairs {repeats}");
    // Mean difference per color value, of 255. JPEG noise is far below this.
    assert!(
        repeats == 0 && nearest.0 >= 8.0,
        "{repeats} identical pairs, nearest (difference, seed, seed) {nearest:?}"
    );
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
    assert!((5..=MAX_PHOTOS).contains(&count));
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

    write_photo(&name(4), EDITED_SEED);
    write_photo(&photos.join("new.jpg"), ADDED_SEED);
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
