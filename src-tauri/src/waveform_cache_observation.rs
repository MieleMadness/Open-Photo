//! Advisory cache namespace observation. Never create, repair, prune or infer media owners.
#[cfg(not(windows))]
use std::path::Path;

#[cfg(windows)]
mod platform {
    use super::super::{digest, valid_key, Record, LIMIT};
    use sha2::{Digest, Sha256};
    use std::{
        fs::{self, File, OpenOptions},
        io::Read,
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        path::{Component, Path, PathBuf},
    };
    use windows_sys::Win32::Storage::FileSystem::*;

    const RECORD_BYTES: u64 = 4096;
    const MAX_DIRECTORIES: usize = 64;
    const UNAVAILABLE: &str = "Waveform cache is busy, linked or unavailable; retry cleanup review";
    const UNSUPPORTED: &str =
        "Waveform cache contains unsupported entries; separate review required";

    #[derive(Debug, PartialEq, Eq)]
    struct Identity {
        volume: u64,
        index: [u8; 16],
    }
    struct Held {
        path: PathBuf,
        file: File,
        identity: Identity,
        directory: bool,
    }
    pub(crate) struct Observation {
        root: PathBuf,
        held: Vec<Held>,
        stamp: [u8; 32],
        present: bool,
    }

    fn identity(file: &File, directory: bool) -> Result<Identity, String> {
        let mut id = std::mem::MaybeUninit::<FILE_ID_INFO>::uninit();
        let mut standard = std::mem::MaybeUninit::<FILE_STANDARD_INFO>::uninit();
        // SAFETY: the owned handle is live and the buffers have their documented sizes.
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileIdInfo,
                id.as_mut_ptr().cast(),
                std::mem::size_of::<FILE_ID_INFO>() as u32,
            )
        } == 0
        {
            return Err(UNAVAILABLE.into());
        }
        // SAFETY: the handle remains live; success initializes the standard-info buffer.
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileStandardInfo,
                standard.as_mut_ptr().cast(),
                std::mem::size_of::<FILE_STANDARD_INFO>() as u32,
            )
        } == 0
        {
            return Err(UNAVAILABLE.into());
        }
        // SAFETY: both calls above succeeded.
        let (id, standard) = unsafe { (id.assume_init(), standard.assume_init()) };
        let metadata = file.metadata().map_err(|_| UNAVAILABLE)?;
        use std::os::windows::fs::MetadataExt;
        if metadata.is_dir() != directory
            || (!directory && !metadata.is_file())
            || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || standard.Directory != directory
            || standard.DeletePending
            || standard.NumberOfLinks == 0
            || (!directory && standard.NumberOfLinks != 1)
            || id.VolumeSerialNumber == 0
            || id.FileId.Identifier == [0; 16]
        {
            return Err(UNAVAILABLE.into());
        }
        Ok(Identity {
            volume: id.VolumeSerialNumber,
            index: id.FileId.Identifier,
        })
    }
    fn open(path: &Path, directory: bool) -> Result<Held, String> {
        let mut options = OpenOptions::new();
        options.read(true).share_mode(if directory {
            FILE_SHARE_READ | FILE_SHARE_WRITE
        } else {
            // Records and an existing lease cannot be written/deleted while observed.
            FILE_SHARE_READ
        });
        options.custom_flags(
            FILE_FLAG_OPEN_REPARSE_POINT
                | if directory {
                    FILE_FLAG_BACKUP_SEMANTICS
                } else {
                    0
                },
        );
        if directory {
            options.access_mode(FILE_READ_ATTRIBUTES);
        }
        let file = options.open(path).map_err(|_| UNAVAILABLE)?;
        let identity = identity(&file, directory)?;
        Ok(Held {
            path: path.into(),
            file,
            identity,
            directory,
        })
    }
    fn record(hash: &mut Sha256, value: &[u8]) {
        hash.update((value.len() as u64).to_le_bytes());
        hash.update(value);
    }
    fn retain(hash: &mut Sha256, held: &mut Vec<Held>, entry: Held) {
        record(hash, &entry.identity.volume.to_le_bytes());
        record(hash, &entry.identity.index);
        held.push(entry);
    }
    fn names(root: &Path, check: &dyn Fn() -> Result<(), String>) -> Result<Vec<String>, String> {
        let mut names = Vec::new();
        for entry in fs::read_dir(root).map_err(|_| UNAVAILABLE)? {
            check()?;
            let entry = entry.map_err(|_| UNAVAILABLE)?;
            if names.len() > LIMIT {
                return Err("Waveform cache exceeds the 128-record review budget".into());
            }
            let name = entry.file_name().into_string().map_err(|_| UNSUPPORTED)?;
            if name != "lease" && !name.strip_suffix(".json").is_some_and(valid_key) {
                return Err(UNSUPPORTED.into());
            }
            names.push(name);
        }
        names.sort();
        Ok(names)
    }
    pub(crate) fn observe(
        root: &Path,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Observation, String> {
        check()?;
        if !root.is_absolute()
            || root
                .components()
                .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
        {
            return Err(UNAVAILABLE.into());
        }
        let ancestors = root
            .ancestors()
            .take(MAX_DIRECTORIES + 1)
            .collect::<Vec<_>>();
        if ancestors.len() > MAX_DIRECTORIES {
            return Err("Waveform cache exceeds the 64-directory review budget".into());
        }
        let mut held = Vec::new();
        let mut hash = Sha256::new();
        record(&mut hash, b"waveform-cache-observation-v1");
        let mut present = true;
        for path in ancestors.into_iter().rev() {
            check()?;
            // Only an absent cache leaf is an observed absence; inaccessible/missing parents fail.
            if path == root {
                match fs::symlink_metadata(path) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        present = false;
                        break;
                    }
                    Err(_) => return Err(UNAVAILABLE.into()),
                    Ok(_) => {}
                }
            }
            retain(&mut hash, &mut held, open(path, true)?);
        }
        record(&mut hash, if present { b"present" } else { b"absent" });
        if present {
            // Never create a missing lease. Cache::open's exclusive read/write lease conflicts.
            let lease = open(&root.join("lease"), false)?;
            if lease.file.metadata().map_err(|_| UNAVAILABLE)?.len() != 0 {
                return Err(UNSUPPORTED.into());
            }
            retain(&mut hash, &mut held, lease);
            let entries = names(root, check)?;
            if !entries.iter().any(|name| name == "lease") {
                return Err(UNAVAILABLE.into());
            }
            for name in &entries {
                check()?;
                record(&mut hash, name.as_bytes());
                if name == "lease" {
                    continue;
                }
                let mut entry = open(&root.join(name), false)?;
                if entry.file.metadata().map_err(|_| UNAVAILABLE)?.len() > RECORD_BYTES {
                    return Err("Waveform record exceeds the 4096-byte review budget".into());
                }
                let mut bytes = Vec::new();
                Read::by_ref(&mut entry.file)
                    .take(RECORD_BYTES + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| UNAVAILABLE)?;
                if bytes.len() as u64 > RECORD_BYTES {
                    return Err(UNSUPPORTED.into());
                }
                let saved: Record = serde_json::from_slice(&bytes).map_err(|_| UNSUPPORTED)?;
                let key = name.strip_suffix(".json").ok_or(UNSUPPORTED)?;
                if saved.version != 1
                    || saved.key != key
                    || saved.peaks.len() != crate::audio_waveform::COLUMNS
                    || saved.peaks.iter().any(|peak| *peak > 100)
                    || saved.digest != digest(key, &saved.peaks)
                {
                    return Err(UNSUPPORTED.into());
                }
                record(&mut hash, &bytes);
                retain(&mut hash, &mut held, entry);
            }
            if entries != names(root, check)? {
                return Err("Waveform cache changed during review; check again".into());
            }
        }
        let result = Observation {
            root: root.into(),
            held,
            stamp: hash.finalize().into(),
            present,
        };
        result.recheck_handles(check)?;
        Ok(result)
    }
    impl Observation {
        fn recheck_handles(&self, check: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
            for held in &self.held {
                check()?;
                if identity(&held.file, held.directory)? != held.identity
                    || open(&held.path, held.directory)?.identity != held.identity
                {
                    return Err("Waveform cache identity changed during review; check again".into());
                }
            }
            check()
        }
        pub(crate) fn recheck(&self, check: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
            self.recheck_handles(check)?;
            let fresh = observe(&self.root, check)?;
            if self.stamp != fresh.stamp {
                return Err("Waveform cache changed during review; check again".into());
            }
            self.recheck_handles(check)
        }
        pub(crate) fn limitation(&self) -> &'static str {
            if self.present {
                "Existing waveform peak-cache records were observed read-only; opaque keys do not establish source/range ownership or selected-media references"
            } else {
                "The waveform peak-cache directory was absent at both checks; absence does not establish media ownership or future cache state"
            }
        }
    }
}
#[cfg(windows)]
pub(crate) use platform::{observe, Observation};

#[cfg(not(windows))]
pub(crate) struct Observation;
#[cfg(not(windows))]
pub(crate) fn observe(_: &Path, _: &dyn Fn() -> Result<(), String>) -> Result<Observation, String> {
    Err("Waveform cache path observation requires Windows; separate review required".into())
}
#[cfg(not(windows))]
impl Observation {
    pub(crate) fn recheck(&self, _: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
        Err("Waveform cache path observation requires Windows".into())
    }
    pub(crate) fn limitation(&self) -> &'static str {
        "Waveform cache was not checked"
    }
}

#[cfg(all(test, windows))]
#[path = "waveform_cache_observation_tests.rs"]
mod tests;
