//! Shared identity for saved media, queued work and AI publication.
use rusqlite::{params, Connection, OptionalExtension};
use std::{fs::File, io::Read, path::Path, time::UNIX_EPOCH};

#[cfg(test)]
thread_local! {
    /// Files this thread has read in full.
    pub(crate) static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Stream content with bounded scratch memory; timestamps alone are not identity.
pub(crate) fn read(path: &Path) -> Result<String, String> {
    read_limited(path, u64::MAX)
}

/// Review callers can bound source reads even if a file is replaced or grows.
pub(crate) fn read_limited(path: &Path, limit: u64) -> Result<String, String> {
    read_limited_cancellable(path, limit, || Ok(()))
}

/// Cooperative cancellation brackets each bounded read; it cannot interrupt an OS call.
pub(crate) fn read_limited_cancellable(
    path: &Path,
    limit: u64,
    mut check: impl FnMut() -> Result<(), String>,
) -> Result<String, String> {
    check()?;
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    read_file_limited_cancellable(path, &mut file, limit, check)
}

/// The caller supplies a freshly opened read-only handle at offset zero.
/// Cleanup uses this to bracket the same content read with physical-identity checks.
pub(crate) fn read_file_limited_cancellable(
    path: &Path,
    file: &mut File,
    limit: u64,
    mut check: impl FnMut() -> Result<(), String>,
) -> Result<String, String> {
    check()?;
    #[cfg(test)]
    READS.set(READS.get() + 1);
    let before = file.metadata().map_err(|e| e.to_string())?;
    if before.len() > limit {
        return Err("Source exceeds this review's read budget".into());
    }
    let modified = before.modified().map_err(|e| e.to_string())?;
    let time = modified
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    let mut hash = crate::source_hash::SourceHash::new(before.len());
    let mut buffer = vec![0_u8; 128 * 1024];
    let mut bytes = 0_u64;
    loop {
        check()?;
        let capacity =
            (buffer.len() as u64).min(limit.saturating_sub(bytes).saturating_add(1)) as usize;
        let count = file
            .read(&mut buffer[..capacity])
            .map_err(|e| e.to_string())?;
        check()?;
        if count == 0 {
            break;
        }
        bytes += count as u64;
        if bytes > before.len() || bytes > limit {
            return Err("Source grew while reading; Sync the library and retry".into());
        }
        hash.update(&buffer[..count])?;
    }
    let after = file.metadata().map_err(|e| e.to_string())?;
    let current = path.metadata().map_err(|e| e.to_string())?;
    check()?;
    if bytes != before.len()
        || after.len() != before.len()
        || after.modified().map_err(|e| e.to_string())? != modified
        || current.len() != before.len()
        || current.modified().map_err(|e| e.to_string())? != modified
    {
        return Err("Source changed while reading; Sync the library and retry".into());
    }
    Ok(format!(
        "source-v1:{}:{}:{}:{}",
        bytes,
        time.as_secs(),
        time.subsec_nanos(),
        hash.finish()?
    ))
}

pub(crate) fn capture(root: &str, path: &str) -> Result<String, String> {
    read(&crate::safe_media_path(root, path)?)
}

/// As `verify`, but Pause does not have to wait until a large file is read.
pub(crate) fn verify_until(
    root: &str,
    path: &str,
    expected: &str,
    check: impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    require_same(&capture_until(root, path, check)?, expected)
}
pub(crate) fn capture_until(
    root: &str,
    path: &str,
    check: impl FnMut() -> Result<(), String>,
) -> Result<String, String> {
    read_limited_cancellable(&crate::safe_media_path(root, path)?, u64::MAX, check)
}

/// The size and exact time of a file match a version, without reading the file.
/// This is a quick check between two full ones and never enough to publish.
pub(crate) fn same_stamp(root: &str, path: &str, version: &str) -> Result<bool, String> {
    let meta = crate::safe_media_path(root, path)?
        .metadata()
        .map_err(|e| e.to_string())?;
    let time = meta
        .modified()
        .map_err(|e| e.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    Ok(version.starts_with(&format!(
        "source-v1:{}:{}:{}:",
        meta.len(),
        time.as_secs(),
        time.subsec_nanos()
    )))
}

pub(crate) fn verify(root: &str, path: &str, expected: &str) -> Result<(), String> {
    require_same(&capture(root, path)?, expected)
}
fn require_same(current: &str, expected: &str) -> Result<(), String> {
    if current != expected {
        return Err("Source changed; Sync the library before retrying AI indexing".into());
    }
    Ok(())
}

/// Missing ledger rows intentionally invalidate all legacy AI results.
pub(crate) fn initialize(db: &Connection) -> Result<(), String> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS ai_source_versions(root TEXT,path TEXT,version TEXT NOT NULL,PRIMARY KEY(root,path));
        CREATE TABLE IF NOT EXISTS ai_staged_versions(root TEXT,path TEXT,version TEXT NOT NULL,PRIMARY KEY(root,path));
        CREATE INDEX IF NOT EXISTS idx_ai_content ON ai_source_versions(substr(version,-64));")
        .map_err(|e| e.to_string())
}

pub(crate) fn matches(
    db: &Connection,
    root: &str,
    path: &str,
    version: &str,
) -> Result<bool, String> {
    db.query_row(
        "SELECT version FROM ai_source_versions WHERE root=?1 AND path=?2",
        params![root, path],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map(|saved| saved.as_deref() == Some(version))
    .map_err(|e| e.to_string())
}

/// The SHA-256 of the file's bytes, without its timestamps. Every version made
/// by `read` ends with it. Anything else has no comparable content.
pub(crate) fn content(version: &str) -> Option<&str> {
    let digest = version.strip_prefix("source-v1:")?.rsplit(':').next()?;
    (digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())).then_some(digest)
}

/// Call inside the same transaction as the result rows; failed verification rolls both back.
pub(crate) fn publish(
    db: &Connection,
    root: &str,
    path: &str,
    version: &str,
) -> Result<(), String> {
    verify(root, path, version)?;
    db.execute("INSERT INTO ai_source_versions VALUES(?1,?2,?3) ON CONFLICT(root,path) DO UPDATE SET version=excluded.version", params![root,path,version])
        .map(|_| ()).map_err(|e| e.to_string())
}

pub(crate) fn add_media_column(db: &Connection) -> Result<(), String> {
    let mut statement = db
        .prepare("PRAGMA table_info(media)")
        .map_err(|e| e.to_string())?;
    let columns = statement
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    if !columns.iter().any(|name| name == "source_version") {
        db.execute("ALTER TABLE media ADD COLUMN source_version TEXT", [])
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_before_open_does_not_touch_an_unavailable_source() {
        let error = read_limited_cancellable(Path::new("missing-synthetic-source"), 10, || {
            Err("synthetic cancellation".into())
        })
        .unwrap_err();
        assert_eq!(error, "synthetic cancellation");
    }
    #[test]
    fn cancellation_between_chunks_stops_hashing_and_preserves_original() {
        let path = std::env::temp_dir().join(format!(
            "openphoto-cancel-version-{}",
            crate::video_project::id()
        ));
        let bytes = vec![7_u8; 512 * 1024];
        std::fs::write(&path, &bytes).unwrap();
        let expected = read(&path).unwrap();
        let mut checkpoints = 0;
        let error = read_limited_cancellable(&path, bytes.len() as u64, || {
            checkpoints += 1;
            if checkpoints == 4 {
                Err("synthetic cancellation".into())
            } else {
                Ok(())
            }
        })
        .unwrap_err();
        assert_eq!(error, "synthetic cancellation");
        assert_eq!(checkpoints, 4);
        assert_eq!(
            read_limited_cancellable(&path, bytes.len() as u64, || Ok(())).unwrap(),
            expected
        );
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(read_limited_cancellable(&path, 1, || Ok(())).is_err());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn preserved_timestamps_and_same_length_replacements_change_identity() {
        let path =
            std::env::temp_dir().join(format!("openphoto-version-{}", crate::video_project::id()));
        std::fs::write(&path, b"first").unwrap();
        let time = path.metadata().unwrap().modified().unwrap();
        let initial = read(&path).unwrap();
        std::fs::write(&path, b"other").unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(time))
            .unwrap();
        let replacement = read(&path).unwrap();
        assert_ne!(initial, replacement);
        std::fs::write(&path, b"larger content").unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(time))
            .unwrap();
        assert_ne!(replacement, read(&path).unwrap());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn a_stamp_matches_until_the_size_or_time_changes() {
        let folder =
            std::env::temp_dir().join(format!("openphoto-stamp-{}", crate::video_project::id()));
        std::fs::create_dir(&folder).unwrap();
        let file = folder.join("clip.mp4");
        std::fs::write(&file, b"first").unwrap();
        let (root, path) = (folder.to_str().unwrap(), file.to_str().unwrap());
        let version = capture(root, path).unwrap();
        let same = || same_stamp(root, path, &version).unwrap();
        READS.set(0);
        assert!(same());
        assert_eq!(READS.get(), 0);
        let handle = File::options().write(true).open(&file).unwrap();
        let time = handle.metadata().unwrap().modified().unwrap();
        handle
            .set_modified(time + std::time::Duration::from_millis(5))
            .unwrap();
        assert!(!same(), "a change within the same second counts");
        handle.set_len(9).unwrap();
        handle.set_modified(time).unwrap();
        assert!(!same());
        drop(handle);
        let error = verify_until(root, path, &version, || Err("stopped".into()));
        assert_eq!(error.unwrap_err(), "stopped");
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn legacy_records_never_count_as_current() {
        let db = Connection::open_in_memory().unwrap();
        initialize(&db).unwrap();
        assert!(!matches(&db, "root", "photo", "source-v1:new").unwrap());
        db.execute(
            "INSERT INTO ai_source_versions VALUES('root','photo','source-v1:old')",
            [],
        )
        .unwrap();
        assert!(!matches(&db, "root", "photo", "source-v1:new").unwrap());
        assert!(matches(&db, "root", "photo", "source-v1:old").unwrap());
    }
}
