//! Stage outputs beside their destination, publishing only complete files without overwrite.
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Remove abandoned exports that creation records prove the app made in this folder.
pub(crate) fn recover_exports(folder: &Path) {
    #[cfg(windows)]
    if let Some(root) = crate::export_records::root() {
        if !crate::vault::excluded_path(folder) {
            crate::export_records::recover(root, folder, crate::export_records::QUIET);
        }
    }
    #[cfg(not(windows))]
    let _ = folder;
}

pub(crate) struct StagedOutput {
    temporary: PathBuf,
    destination: PathBuf,
    file: Option<File>,
    verified_closed: bool,
    /// Set for exports. Only this file may then be published or removed.
    #[cfg(windows)]
    owned: Option<crate::export_records::Owned>,
    /// Only for a file whose identity is proven.
    #[cfg(windows)]
    record: Option<crate::export_records::Record>,
}

impl StagedOutput {
    pub fn new(destination: &Path) -> Result<Self, String> {
        Self::prepare(destination, false, crate::vault::excluded_path)
    }
    /// An output in a folder the user chose. A file abandoned by a crash is removed by a later
    /// export to that folder, but only when a creation record proves that the app made it.
    /// Nothing can take the staging path while the export writes, and cancelling, failing and
    /// publishing leave a file alone that takes it after that.
    #[cfg(windows)]
    pub(crate) fn new_export(destination: &Path) -> Result<Self, String> {
        Self::new_recorded(destination, crate::export_records::root())
    }
    #[cfg(not(windows))]
    pub(crate) fn new_export(destination: &Path) -> Result<Self, String> {
        Self::new(destination)
    }
    #[cfg(windows)]
    pub(crate) fn new_recorded(destination: &Path, records: Option<&Path>) -> Result<Self, String> {
        Self::new_held(destination, records, crate::export_records::Owned::hold)
    }
    #[cfg(windows)]
    pub(crate) fn new_held(
        destination: &Path,
        records: Option<&Path>,
        hold: impl FnOnce(&File) -> crate::export_records::Owned,
    ) -> Result<Self, String> {
        use crate::export_records::{recover, Owned, Record, QUIET};
        let mut output = Self::create(destination, false, true, crate::vault::excluded_path)?;
        output.owned = output.file.as_ref().map(hold);
        if let (Some(root), Some(folder), Some(file)) =
            (records, output.temporary.parent(), output.file.as_ref())
        {
            recover(root, folder, QUIET);
            if matches!(output.owned, Some(Owned::Proven(_))) {
                output.record = Record::create(root, folder, &output.temporary, file);
            }
        }
        Ok(output)
    }
    pub(crate) fn new_ciphertext(target: &crate::vault::CiphertextTarget) -> Result<Self, String> {
        Self::prepare(target.path(), true, crate::vault::excluded_path)
    }
    fn prepare(
        destination: &Path,
        ciphertext: bool,
        private: impl Fn(&Path) -> bool,
    ) -> Result<Self, String> {
        Self::create(destination, ciphertext, false, private)
    }
    /// `protect`: refuse to share deletion while the file is open.
    fn create(
        destination: &Path,
        ciphertext: bool,
        protect: bool,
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
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(
            ".openphoto-{}-{stamp}-{sequence}.tmp",
            std::process::id()
        ));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(windows)]
        if protect {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
            // FFmpeg opens the path itself, reading and writing.
            options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        }
        #[cfg(not(windows))]
        let _ = protect;
        let file = options.open(&temporary).map_err(|e| e.to_string())?;
        Ok(Self {
            temporary,
            destination,
            file: Some(file),
            verified_closed: false,
            #[cfg(windows)]
            owned: None,
            #[cfg(windows)]
            record: None,
        })
    }

    pub fn file(&mut self) -> &mut File {
        self.file.as_mut().expect("output is open until commit")
    }
    fn close(&mut self) {
        let file = self.file.take();
        #[cfg(windows)]
        if let (Some(owned), Some(file)) = (self.owned.as_mut(), file) {
            owned.release(file);
        }
        #[cfg(not(windows))]
        drop(file);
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
        self.close();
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
        self.close();
        // From here the file may become the user's, so no record may refer to it.
        #[cfg(windows)]
        if let Some(record) = self.record.take() {
            record.retire();
        }
        #[cfg(windows)]
        if let Some(owned) = self.owned.as_ref() {
            owned.publish(&self.temporary, &self.destination)?;
            return Ok(self.destination.clone());
        }
        publish(&self.temporary, &self.destination).map_err(|e| e.to_string())?;
        Ok(self.destination.clone())
    }
}

impl Drop for StagedOutput {
    fn drop(&mut self) {
        let file = self.file.take();
        #[cfg(windows)]
        if let Some(owned) = self.owned.take() {
            // Keep the record when another program blocks removal, so a later export can retry.
            if owned.discard(file, &self.temporary) {
                if let Some(record) = self.record.take() {
                    record.retire();
                }
            }
            return;
        }
        drop(file);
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

    #[test]
    fn preparing_an_export_preserves_unowned_staging_lookalikes() {
        let directory = std::env::temp_dir().join(format!(
            "openphoto-unowned-output-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&directory).unwrap();
        // A filename, timestamp and obsolete process ID cannot prove ownership.
        let unrelated = directory.join(".openphoto-12345-1798000000000000000-1.tmp");
        let mut file = File::create_new(&unrelated).unwrap();
        file.write_all(b"other application").unwrap();
        file.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000))
            .unwrap();
        drop(file);
        let destination = directory.join("export.png");
        drop(StagedOutput::prepare(&destination, false, |_| false).unwrap());
        assert_eq!(fs::read(&unrelated).unwrap(), b"other application");
        fs::remove_file(unrelated).unwrap();
        fs::remove_dir(directory).unwrap();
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
