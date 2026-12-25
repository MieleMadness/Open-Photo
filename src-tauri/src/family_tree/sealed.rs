//! A new file that nothing else can reach until it is complete and has its final name.
//!
//! One handle creates the file, writes it, reads it back, renames it and, when it is not kept,
//! deletes it. No step opens the staging path again, so a file that someone puts there is never
//! written, published or deleted. The handle shares nothing, so no other program can write into
//! the file either, and Windows refuses to rename the folders above it on a local drive.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[cfg(windows)]
pub(super) struct Sealed {
    file: fs::File,
    destination: PathBuf,
    named: bool,
}

#[cfg(windows)]
impl Sealed {
    pub(super) fn write(destination: &Path, bytes: &[u8]) -> io::Result<Self> {
        use std::{
            io::{Read, Seek, Write},
            os::windows::fs::OpenOptionsExt,
        };
        use windows_sys::Win32::{
            Foundation::{GENERIC_READ, GENERIC_WRITE},
            Storage::FileSystem::{DELETE, FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_WRITE_THROUGH},
        };
        let refused = |text| io::Error::new(io::ErrorKind::InvalidInput, text);
        let (Some(parent), Some(name)) = (destination.parent(), destination.file_name()) else {
            return Err(refused("no folder or filename"));
        };
        let folder = fs::canonicalize(parent)?;
        let destination = folder.join(name);
        if crate::vault::excluded_path(&destination) {
            return Err(refused("private vault storage"));
        }
        if fs::symlink_metadata(&destination).is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let file = fs::OpenOptions::new()
            .write(true)
            .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_WRITE_THROUGH)
            .create_new(true)
            .open(folder.join(format!(
                ".openphoto-family-{}.tmp",
                crate::video_project::id()
            )))?;
        let mut sealed = Self {
            file,
            destination,
            named: false,
        };
        // Until it is published, Windows deletes the file when this handle closes, also when the
        // app crashes. A drive that refuses this still gets the deletion in `drop`.
        crate::export_records::delete_on_close(&sealed.file, true);
        sealed.file.write_all(bytes)?;
        sealed.file.sync_all()?;
        sealed.file.rewind()?;
        let mut saved = Vec::with_capacity(bytes.len());
        (&sealed.file).read_to_end(&mut saved)?;
        if saved != bytes {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(sealed)
    }

    /// Give this exact file its final name. An existing name is an error.
    pub(super) fn publish(mut self) -> io::Result<PathBuf> {
        use crate::export_records::{delete_on_close, rename_beside};
        delete_on_close(&self.file, false);
        rename_beside(&self.file, &self.destination)?;
        // It is the user's file from here on.
        self.named = true;
        Ok(self.destination.clone())
    }
}

#[cfg(windows)]
impl Drop for Sealed {
    fn drop(&mut self) {
        if !self.named && !crate::export_records::delete_on_close(&self.file, true) {
            // The empty file stays, without family details.
            let _ = self.file.set_len(0);
        }
    }
}

/// The app ships for Windows. Elsewhere the shared writer still never replaces a file.
#[cfg(not(windows))]
pub(super) struct Sealed(crate::safe_output::StagedOutput);

#[cfg(not(windows))]
impl Sealed {
    pub(super) fn write(destination: &Path, bytes: &[u8]) -> io::Result<Self> {
        use io::Write;
        let mut staged =
            crate::safe_output::StagedOutput::new(destination).map_err(io::Error::other)?;
        staged.file().write_all(bytes)?;
        Ok(Self(staged))
    }
    pub(super) fn publish(self) -> io::Result<PathBuf> {
        self.0.commit().map_err(io::Error::other)
    }
}

/// Keeps a folder from being renamed, deleted or replaced while the result is held. `None` when
/// it is a link or cannot be opened.
#[cfg(windows)]
pub(super) fn pin(folder: &Path) -> Option<fs::File> {
    crate::export_records::plain_directory(folder)
}
#[cfg(not(windows))]
pub(super) fn pin(folder: &Path) -> Option<fs::File> {
    fs::File::open(folder).ok()
}

/// Opens a chosen file for one complete read. No program can be writing it at that time.
pub(super) fn open_steady(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    options.open(path)
}
