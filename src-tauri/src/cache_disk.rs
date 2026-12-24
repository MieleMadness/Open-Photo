use sha2::{Digest, Sha256};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_DISK_ITEMS: usize = 256;
const MAX_CACHED_BYTES: usize = 8 * 1024 * 1024;

// Only synchronous tests can override the cache root; never change process-wide
// environment variables or touch the user's preview cache from these fixtures.
#[cfg(test)]
std::thread_local! {
    static TEST_DIRECTORY: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
#[must_use]
pub(crate) struct TestDirectory {
    previous: Option<PathBuf>,
    _thread_bound: std::marker::PhantomData<std::rc::Rc<()>>,
}

#[cfg(test)]
pub(crate) fn test_directory(path: PathBuf) -> TestDirectory {
    let previous = TEST_DIRECTORY.with(|directory| directory.replace(Some(path)));
    TestDirectory {
        previous,
        _thread_bound: std::marker::PhantomData,
    }
}

#[cfg(test)]
impl Drop for TestDirectory {
    fn drop(&mut self) {
        TEST_DIRECTORY.with(|directory| {
            let _ = directory.replace(self.previous.take());
        });
    }
}

#[cfg(test)]
fn directory() -> Option<PathBuf> {
    let path = TEST_DIRECTORY.with(|directory| directory.borrow().clone())?;
    fs::create_dir_all(&path).ok()?;
    Some(path)
}

#[cfg(not(test))]
fn directory() -> Option<PathBuf> {
    let path = dirs::cache_dir()?.join("Open-Photo").join("previews-v1");
    fs::create_dir_all(&path).ok()?;
    Some(path)
}

fn location(key: &str) -> Option<PathBuf> {
    let digest = Sha256::digest(key.as_bytes());
    let name: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    Some(directory()?.join(format!("{name}.png")))
}

pub fn read(key: &str) -> Option<Vec<u8>> {
    let path = location(key)?;
    let metadata = fs::metadata(&path).ok()?;
    if metadata.len() > MAX_CACHED_BYTES as u64 {
        return None;
    }
    fs::read(path).ok()
}

pub fn write(key: &str, bytes: &[u8]) {
    if bytes.len() > MAX_CACHED_BYTES {
        return;
    }
    let Some(path) = location(key) else {
        return;
    };
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let temporary = path.with_extension(format!("{}.{}.tmp", std::process::id(), timestamp));
    if fs::write(&temporary, bytes).is_err() {
        return;
    }
    if fs::rename(&temporary, &path).is_err() {
        let _ = fs::remove_file(&temporary);
    }
    prune();
}

/// Only names built by `location`: a lowercase SHA-256 digest plus `.png`.
fn generated_name(name: &str) -> bool {
    name.strip_suffix(".png").is_some_and(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}

// Anything this cache did not name itself, and any link, is neither counted nor removed.
fn prune() {
    let Some(directory) = directory() else {
        return;
    };
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            if !entry.file_name().to_str().is_some_and(generated_name)
                || !entry.file_type().ok()?.is_file()
            {
                return None;
            }
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((modified, entry.path()))
        })
        .collect();
    if files.len() <= MAX_DISK_ITEMS {
        return;
    }
    files.sort_by_key(|(modified, _)| *modified);
    let excess = files.len() - MAX_DISK_ITEMS;
    for (_, path) in files.into_iter().take(excess) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_previews_are_not_cached() {
        let root = crate::tests::temp_root();
        let _directory = test_directory(root.join("cache"));
        let key = "too-large";
        write(key, &vec![0_u8; MAX_CACHED_BYTES + 1]);
        assert!(read(key).is_none());
        fs::remove_dir_all(root).unwrap();
    }

    fn aged(path: &std::path::Path, bytes: &[u8], seconds: u64) {
        fs::write(path, bytes).unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(
                fs::FileTimes::new()
                    .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(seconds)),
            )
            .unwrap();
    }

    #[test]
    fn pruning_removes_only_the_oldest_generated_previews() {
        let root = crate::tests::temp_root();
        let cache = root.join("cache");
        let _directory = test_directory(cache.clone());
        fs::create_dir_all(&cache).unwrap();
        let foreign = [
            "holiday.png".to_string(),
            format!("{}.png", "A".repeat(64)),
            format!("{}.png", "a".repeat(63)),
            format!("{}.png.bak", "a".repeat(64)),
        ];
        for name in &foreign {
            aged(&cache.join(name), b"personal picture", 1_000);
        }
        // A folder can carry a generated name without being a cached preview.
        let folder = cache.join(format!("{}.png", "f".repeat(64)));
        fs::create_dir(&folder).unwrap();
        let owned = |number: u64| cache.join(format!("{number:064x}.png"));
        for number in 0..=MAX_DISK_ITEMS as u64 {
            aged(&owned(number), b"p", 2_000 + number);
        }
        prune();
        for name in &foreign {
            assert_eq!(fs::read(cache.join(name)).unwrap(), b"personal picture");
        }
        assert!(folder.is_dir());
        assert!(!owned(0).exists());
        assert!((1..=MAX_DISK_ITEMS as u64).all(|number| owned(number).is_file()));
        // Ordinary writes use the recognised name and still displace the oldest entry.
        write("new-preview", b"new");
        assert_eq!(read("new-preview").as_deref(), Some(&b"new"[..]));
        assert!(!owned(1).exists());
        assert!(owned(2).is_file());
        assert_eq!(
            fs::read(cache.join("holiday.png")).unwrap(),
            b"personal picture"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn scoped_cache_directories_restore_and_isolate_parallel_writers() {
        let root = crate::tests::temp_root();
        let _directory = test_directory(root.join("outer"));
        write("same-key", b"outer");
        {
            let _nested = test_directory(root.join("nested"));
            assert!(read("same-key").is_none());
            write("same-key", b"nested");
            assert_eq!(read("same-key").as_deref(), Some(&b"nested"[..]));
        }
        assert_eq!(read("same-key").as_deref(), Some(&b"outer"[..]));
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                let _worker_directory = test_directory(root.join("worker"));
                assert!(read("same-key").is_none());
                write("same-key", b"worker");
                assert_eq!(read("same-key").as_deref(), Some(&b"worker"[..]));
            });
            assert_eq!(read("same-key").as_deref(), Some(&b"outer"[..]));
            worker.join().unwrap();
        });
        assert_eq!(read("same-key").as_deref(), Some(&b"outer"[..]));
        fs::remove_dir_all(root).unwrap();
    }
}
