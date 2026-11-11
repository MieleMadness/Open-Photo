//! Small, disposable peak records; no paths, PCM, media or vault data are cached.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
const LIMIT: usize = 128;
#[path = "waveform_cache_observation.rs"]
pub(crate) mod observation;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u32,
    key: String,
    peaks: Vec<u8>,
    digest: String,
}
pub(crate) struct Cache {
    root: PathBuf,
    _parent: File,
    _directory: File,
    _lease: File,
}
fn plain_file(path: &Path, directory: bool) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        options
            .share_mode(FILE_SHARE_READ | if directory { FILE_SHARE_WRITE } else { 0 })
            .custom_flags(
                FILE_FLAG_OPEN_REPARSE_POINT
                    | if directory {
                        FILE_FLAG_BACKUP_SEMANTICS
                    } else {
                        0
                    },
            );
    }
    let file = options.open(path).map_err(|e| e.to_string())?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if metadata.is_dir() != directory
        || fs::symlink_metadata(path)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_symlink()
    {
        return Err("Waveform cache location is not a regular owned entry".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes()
            & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
            != 0
        {
            return Err("Waveform cache links are not supported".into());
        }
    }
    #[cfg(windows)]
    if !directory {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        // SAFETY: the owned handle is live and the API initializes the buffer on success.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0
            || unsafe { info.assume_init() }.nNumberOfLinks != 1
        {
            return Err("Linked waveform cache entries are not supported".into());
        }
    }
    Ok(file)
}
fn valid_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit())
}
fn digest(key: &str, peaks: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(key);
    hash.update(peaks);
    format!("{:x}", hash.finalize())
}
pub(crate) fn key(hash: &str, bytes: u64, stream: usize, offset: f64, duration: f64) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!(
            "waveform-v1:{}:{}:{hash}:{bytes}:{stream}:{}:{}:8000:{}",
            crate::video_engine::VERSION,
            crate::video_engine::ARCHIVE_SHA256,
            offset.to_bits(),
            duration.to_bits(),
            crate::audio_waveform::COLUMNS
        ))
    )
}
fn read_record(path: &Path, key: &str) -> Option<Vec<u8>> {
    let mut file = plain_file(path, false).ok()?;
    if file.metadata().ok()?.len() > 4096 {
        return None;
    }
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(4097)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 4096 {
        return None;
    }
    let record: Record = serde_json::from_slice(&bytes).ok()?;
    (record.version == 1
        && record.key == key
        && record.peaks.len() == crate::audio_waveform::COLUMNS
        && record.peaks.iter().all(|p| *p <= 100)
        && record.digest == digest(key, &record.peaks))
    .then_some(record.peaks)
}
impl Cache {
    pub(crate) fn default_location() -> Option<Self> {
        let base = dirs::data_local_dir()?.join("Open-Photo");
        if !base.exists() {
            fs::create_dir(&base).ok()?;
        }
        Self::open(base.join("audio-waveforms-v1")).ok()
    }
    pub(crate) fn open(root: PathBuf) -> Result<Self, String> {
        if !root.is_absolute() {
            return Err("Waveform cache location unavailable".into());
        }
        let parent = plain_file(
            root.parent().ok_or("Waveform cache parent unavailable")?,
            true,
        )?;
        if !root.exists() {
            fs::create_dir(&root).map_err(|e| e.to_string())?;
        }
        let directory = plain_file(&root, true)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0).custom_flags(
                windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT,
            );
        }
        let lease = options
            .open(root.join("lease"))
            .map_err(|e| e.to_string())?;
        let metadata = lease.metadata().map_err(|e| e.to_string())?;
        if !metadata.is_file() {
            return Err("Invalid waveform cache lease".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes()
                & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
                != 0
            {
                return Err("Waveform cache lease is linked".into());
            }
        }

        Ok(Self {
            root,
            _parent: parent,
            _directory: directory,
            _lease: lease,
        })
    }
    pub(crate) fn read(&self, key: &str) -> Option<Vec<u8>> {
        if !valid_key(key) {
            return None;
        }
        let path = self.root.join(format!("{key}.json"));
        let result = read_record(&path, key);
        // Disposable v1 entries are rebuilt after corruption; do not follow/remove links.
        if result.is_none() && plain_file(&path, false).is_ok() {
            let _ = fs::remove_file(path);
        }
        result
    }
    fn write(&self, key: &str, peaks: &[u8], cancel: &impl Fn() -> bool) -> Result<(), String> {
        if !valid_key(key)
            || peaks.len() != crate::audio_waveform::COLUMNS
            || peaks.iter().any(|p| *p > 100)
            || cancel()
        {
            return Err("Invalid or cancelled waveform cache record".into());
        }
        if !self.reserve() {
            return Err("Waveform cache budget is currently in use".into());
        }
        let record = Record {
            version: 1,
            key: key.into(),
            peaks: peaks.to_vec(),
            digest: digest(key, peaks),
        };
        let destination = self.root.join(format!("{key}.json"));
        let mut output = crate::safe_output::StagedOutput::new(&destination)?;
        output
            .file()
            .write_all(&serde_json::to_vec(&record).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        output.verify_closed(|path| {
            if read_record(path, key).as_deref() == Some(peaks) {
                Ok(())
            } else {
                Err("Waveform cache verification failed".into())
            }
        })?;
        if cancel() {
            return Err("Waveform cache write cancelled".into());
        }
        output.commit()?;
        self.prune();
        Ok(())
    }
    fn reserve(&self) -> bool {
        self.trim(LIMIT.saturating_sub(1));
        self.entries().is_ok_and(|entries| entries.len() < LIMIT)
    }
    fn entries(&self) -> Result<Vec<(std::time::SystemTime, PathBuf)>, String> {
        let entries = fs::read_dir(&self.root).map_err(|e| e.to_string())?;
        let mut owned = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json")
                || !path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(valid_key)
                || !entry.file_type().map_err(|e| e.to_string())?.is_file()
            {
                continue;
            }
            owned.push((
                entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH),
                path,
            ));
        }
        Ok(owned)
    }
    fn prune(&self) {
        self.trim(LIMIT);
    }
    fn trim(&self, limit: usize) {
        let Ok(mut owned) = self.entries() else {
            return;
        };
        if owned.len() > limit {
            owned.sort_by_key(|(time, _)| *time);
            let excess = owned.len() - limit;
            for (_, path) in owned.into_iter().take(excess) {
                let _ = fs::remove_file(path);
            }
        }
    }
}
/// Authorization is mandatory even on a cache hit. Cache failures never prevent editing.
pub(crate) fn measure(
    cache: Option<&Cache>,
    key: &str,
    decode: impl FnOnce() -> Result<Vec<u8>, String>,
    authorize: impl Fn() -> Result<(), String>,
) -> Result<Vec<u8>, String> {
    authorize()?;
    if let Some(peaks) = cache.and_then(|c| c.read(key)) {
        authorize()?;
        return Ok(peaks);
    }
    let peaks = decode()?;
    authorize()?;
    if peaks.len() != crate::audio_waveform::COLUMNS || peaks.iter().any(|p| *p > 100) {
        return Err("Waveform measurements could not be verified".into());
    }
    if let Some(cache) = cache {
        let _ = cache.write(key, &peaks, &|| authorize().is_err());
    }
    authorize()?;
    Ok(peaks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn warm_cache_verifies_authority_and_keys_bind_source_range_and_stream() {
        let parent = std::env::temp_dir().join(format!(
            "openphoto-waveform-cache-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&parent).unwrap();
        let cache = Cache::open(parent.join("cache")).unwrap();
        let key = key(&"a".repeat(64), 100, 0, 0.0, 300.0);
        let count = Cell::new(0);
        let decode = || {
            count.set(count.get() + 1);
            Ok(vec![50; 64])
        };
        assert_eq!(
            measure(Some(&cache), &key, decode, || Ok(())).unwrap(),
            vec![50; 64]
        );
        measure(Some(&cache), &key, decode, || Ok(())).unwrap();
        assert_eq!(count.get(), 1);
        assert!(measure(Some(&cache), &key, decode, || Err("revoked".into())).is_err());
        assert_eq!(count.get(), 1);
        let checks = Cell::new(0);
        assert!(measure(
            Some(&cache),
            &key,
            || panic!("cache hit should not decode"),
            || {
                let before = checks.get();
                checks.set(before + 1);
                if before == 0 {
                    Ok(())
                } else {
                    Err("revoked during cache read".into())
                }
            }
        )
        .is_err());
        assert_eq!(
            measure(None, &key, || Ok(vec![25; 64]), || Ok(())).unwrap(),
            vec![25; 64]
        );
        for changed in [
            super::key("same-bytes:different-relinked-path", 100, 0, 0.0, 300.0),
            super::key(&"b".repeat(64), 100, 0, 0.0, 300.0),
            super::key(&"a".repeat(64), 101, 0, 0.0, 300.0),
            super::key(&"a".repeat(64), 100, 1, 0.0, 300.0),
            super::key(&"a".repeat(64), 100, 0, 1.0, 300.0),
            super::key(&"a".repeat(64), 100, 0, 0.0, 301.0),
        ] {
            assert_ne!(changed, key);
        }
        fs::write(cache.root.join(format!("{key}.json")), b"damaged").unwrap();
        measure(Some(&cache), &key, decode, || Ok(())).unwrap();
        assert_eq!(count.get(), 2);
        measure(Some(&cache), &key, decode, || Ok(())).unwrap();
        assert_eq!(count.get(), 2);
        #[cfg(windows)]
        assert!(Cache::open(cache.root.clone()).is_err());
        drop(cache);
        fs::remove_dir_all(parent).unwrap();
    }
    #[test]
    fn cancelled_measurements_do_not_publish_and_cache_stays_bounded() {
        let parent = std::env::temp_dir().join(format!(
            "openphoto-waveform-cache-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&parent).unwrap();
        let cache = Cache::open(parent.join("cache")).unwrap();
        let cancelled = Cell::new(false);
        let key = key("source", 1, 0, 0.0, 1.0);
        assert!(measure(
            Some(&cache),
            &key,
            || {
                cancelled.set(true);
                Ok(vec![1; 64])
            },
            || if cancelled.get() {
                Err("cancelled".into())
            } else {
                Ok(())
            }
        )
        .is_err());
        assert!(cache.read(&key).is_none());
        for index in 0..LIMIT + 3 {
            cache
                .write(
                    &super::key("source", index as u64 + 1, 0, 0.0, 1.0),
                    &[1; 64],
                    &|| false,
                )
                .unwrap();
        }
        assert_eq!(cache.entries().unwrap().len(), LIMIT);
        assert!(cache.read("../source").is_none());
        drop(cache);
        fs::remove_dir_all(parent).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn sharing_denials_cannot_grow_the_cache_past_its_budget() {
        let parent = std::env::temp_dir().join(format!(
            "openphoto-waveform-cache-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&parent).unwrap();
        let cache = Cache::open(parent.join("cache")).unwrap();
        for index in 0..LIMIT {
            cache
                .write(
                    &key("source", index as u64 + 1, 0, 0.0, 1.0),
                    &[1; 64],
                    &|| false,
                )
                .unwrap();
        }
        let held = cache
            .entries()
            .unwrap()
            .iter()
            .map(|(_, path)| plain_file(path, false).unwrap())
            .collect::<Vec<_>>();
        let other = key("source", 999, 0, 0.0, 1.0);
        assert!(cache.write(&other, &[1; 64], &|| false).is_err());
        assert!(cache.read(&other).is_none());
        assert_eq!(cache.entries().unwrap().len(), LIMIT);
        drop(held);
        cache.write(&other, &[1; 64], &|| false).unwrap();
        assert_eq!(cache.entries().unwrap().len(), LIMIT);
        drop(cache);
        fs::remove_dir_all(parent).unwrap();
    }
}
