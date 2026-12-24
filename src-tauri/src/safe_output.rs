//! Stage outputs beside their destination, publishing only complete files without overwrite.
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(crate) struct StagedOutput {
    temporary: PathBuf,
    destination: PathBuf,
    file: Option<File>,
    verified_closed: bool,
}

impl StagedOutput {
    pub fn new(destination: &Path) -> Result<Self, String> {
        Self::prepare(destination, false, crate::vault::excluded_path)
    }
    pub(crate) fn new_ciphertext(target: &crate::vault::CiphertextTarget) -> Result<Self, String> {
        Self::prepare(target.path(), true, crate::vault::excluded_path)
    }
    fn prepare(
        destination: &Path,
        ciphertext: bool,
        private: impl Fn(&Path) -> bool,
    ) -> Result<Self, String> {
        let parent = fs::canonicalize(
            destination
                .parent()
                .ok_or("Choose an existing output folder")?,
        )
        .map_err(|e| e.to_string())?;
        let destination = parent.join(destination.file_name().ok_or("Choose an output filename")?);
        if !ciphertext && private(&destination) {
            return Err("Private vault storage accepts only encrypted vault objects. Choose another output folder.".into());
        }
        if destination.exists() {
            return Err("That output already exists; choose a new filename".into());
        }
        #[cfg(windows)]
        if !ciphertext {
            leftovers::clear_once(&parent);
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(
            ".openphoto-{}-{stamp}-{sequence}.tmp",
            std::process::id()
        ));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            temporary,
            destination,
            file: Some(file),
            verified_closed: false,
        })
    }

    pub fn file(&mut self) -> &mut File {
        self.file.as_mut().expect("output is open until commit")
    }

    /// Native encoders may write only this unique, already-owned staging file.
    pub(crate) fn temporary_path(&self) -> &Path {
        &self.temporary
    }

    /// Close native writers before verification acquires a read-only ownership handle.
    pub(crate) fn verify_closed(
        &mut self,
        verify: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        self.file().sync_all().map_err(|e| e.to_string())?;
        self.file.take();
        verify(&self.temporary)?;
        self.verified_closed = true;
        Ok(())
    }
    pub fn commit(mut self) -> Result<PathBuf, String> {
        if let Some(file) = self.file.as_ref() {
            file.sync_all().map_err(|e| e.to_string())?;
        } else if !self.verified_closed {
            return Err("Staged output has not passed closed-file verification".into());
        }
        self.file.take();
        publish(&self.temporary, &self.destination).map_err(|e| e.to_string())?;
        Ok(self.destination.clone())
    }
}

/// Unfinished outputs from an app run that ended without cleaning up.
#[cfg(windows)]
mod leftovers {
    use std::{
        collections::HashSet,
        fs::{self, OpenOptions},
        os::windows::{
            fs::{MetadataExt, OpenOptionsExt},
            io::AsRawHandle,
        },
        path::{Path, PathBuf},
        sync::Mutex,
        time::Duration,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FileDispositionInfo, SetFileInformationByHandle, DELETE, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    };

    pub(super) const MINIMUM_AGE: Duration = Duration::from_secs(24 * 60 * 60);
    const MAX_ENTRIES: usize = 50_000;

    /// Best effort, once per folder and app run, so a batch export lists its folder once.
    pub(super) fn clear_once(folder: &Path) {
        static SEEN: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
        let first = SEEN.lock().is_ok_and(|mut seen| {
            seen.get_or_insert_with(HashSet::new)
                .insert(folder.to_path_buf())
        });
        if first {
            clear(folder, MINIMUM_AGE);
        }
    }
    pub(super) fn clear(folder: &Path, minimum_age: Duration) {
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for entry in entries.take(MAX_ENTRIES).flatten() {
            let owner = entry.file_name().to_str().and_then(owner);
            if owner.is_some_and(|pid| !crate::video_preview::process_running(pid)) {
                let _ = remove(&entry.path(), minimum_age);
            }
        }
    }
    /// The process ID in a name that `prepare` generates, and in no other name.
    pub(super) fn owner(name: &str) -> Option<u32> {
        let mut parts = name
            .strip_prefix(".openphoto-")?
            .strip_suffix(".tmp")?
            .split('-');
        let (pid, stamp, sequence) = (parts.next()?, parts.next()?, parts.next()?);
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if parts.next().is_some() || stamp.len() != 19 || !digits(stamp) || !digits(sequence) {
            return None;
        }
        digits(pid).then(|| pid.parse().ok())?
    }
    /// The process may run on another computer when the folder is shared. Opening without
    /// sharing fails while any program holds the file, and the same handle deletes it.
    fn remove(path: &Path, minimum_age: Duration) -> Option<()> {
        let file = OpenOptions::new()
            .access_mode(DELETE | FILE_READ_ATTRIBUTES)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
            .ok()?;
        let metadata = file.metadata().ok()?;
        if !metadata.is_file()
            || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || metadata.modified().ok()?.elapsed().ok()? < minimum_age
        {
            return None;
        }
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        // SAFETY: the handle is live and the buffer has the exact documented type and size.
        let removed = unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileDispositionInfo,
                (&raw const disposition).cast(),
                std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        };
        (removed != 0).then_some(())
    }
}

impl Drop for StagedOutput {
    fn drop(&mut self) {
        self.file.take();
        let _ = fs::remove_file(&self.temporary);
    }
}

#[cfg(windows)]
pub(crate) fn publish(source: &Path, destination: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    // SAFETY: both buffers are NUL-terminated and live through the call. No replace flag is used.
    let result = unsafe {
        windows_sys::Win32::Storage::FileSystem::MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            windows_sys::Win32::Storage::FileSystem::MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub(crate) fn publish(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::hard_link(source, destination)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ordinary_outputs_cannot_create_plaintext_inside_private_storage() {
        let root = std::env::temp_dir().join(format!(
            "openphoto-private-output-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir(&root).unwrap();
        let canonical = std::fs::canonicalize(&root).unwrap();
        let destination = root.join("plaintext.jpg");
        assert!(
            super::StagedOutput::prepare(&destination, false, |path| path.starts_with(&canonical))
                .is_err()
        );
        assert!(std::fs::read_dir(&root).unwrap().next().is_none());
        std::fs::remove_dir(root).unwrap();
    }
    use super::*;
    use std::io::Write;

    #[cfg(windows)]
    #[test]
    fn only_old_closed_outputs_of_an_ended_app_run_are_removed() {
        use std::time::Duration;
        // A process that has really ended, so its ID is not in use.
        let mut child = std::process::Command::new("cmd")
            .args(["/c", "exit"])
            .spawn()
            .unwrap();
        let ended = child.id();
        child.wait().unwrap();
        drop(child);
        let directory = std::env::temp_dir().join(format!(
            "openphoto-leftovers-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&directory).unwrap();
        let stamp = "1798000000000000000";
        let leftover = directory.join(format!(".openphoto-{ended}-{stamp}-0.tmp"));
        let open = directory.join(format!(".openphoto-{ended}-{stamp}-1.tmp"));
        let kept = [
            format!(".openphoto-{}-{stamp}-2.tmp", std::process::id()),
            format!(".openphoto-xmp-{ended}-{stamp}-3.tmp"),
            format!(".openphoto-{ended}-{stamp}-4.jpg"),
            format!(".openphoto-{ended}-5.tmp"),
            format!("openphoto-{ended}-{stamp}-6.tmp"),
            "photo.jpg".into(),
        ]
        .map(|name| directory.join(name));
        for path in kept.iter().chain([&leftover, &open]) {
            fs::write(path, b"synthetic").unwrap();
        }
        let folder = directory.join(format!(".openphoto-{ended}-{stamp}-7.tmp"));
        fs::create_dir(&folder).unwrap();
        // A recent file is kept, whatever its name says.
        leftovers::clear(&directory, leftovers::MINIMUM_AGE);
        assert!(leftover.exists());
        let held = File::open(&open).unwrap();
        leftovers::clear(&directory, Duration::ZERO);
        assert!(!leftover.exists());
        assert!(open.exists() && folder.is_dir());
        assert!(kept.iter().all(|path| path.exists()));
        drop(held);
        leftovers::clear(&directory, Duration::ZERO);
        assert!(!open.exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cancelled_or_failed_outputs_never_publish_and_racing_destinations_survive() {
        let directory = std::env::temp_dir().join(format!(
            "openphoto-output-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let destination = directory.join("export.png");
        {
            let mut output = StagedOutput::new(&destination).unwrap();
            output.file().write_all(b"partial").unwrap();
        }
        assert!(!destination.exists());
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
        let mut output = StagedOutput::new(&destination).unwrap();
        output.file().write_all(b"complete").unwrap();
        fs::write(&destination, b"other app").unwrap();
        assert!(output.commit().is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"other app");
        fs::remove_file(&destination).unwrap();
        let mut output = StagedOutput::new(&destination).unwrap();
        output.file().write_all(b"complete").unwrap();
        output.commit().unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"complete");
        fs::remove_dir_all(directory).unwrap();
    }
}
