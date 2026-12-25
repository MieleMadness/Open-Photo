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
    /// Windows accepted that this file is deleted when the handle closes.
    armed: bool,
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
            armed: false,
            named: false,
        };
        // Until it is published, Windows deletes the file when this handle closes, also when the
        // app crashes. A drive that refuses this still gets the deletion in `drop`.
        sealed.armed = mark(&sealed.file, true);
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
        // Windows would still delete the file after a success message, so this has to work. Where
        // the deletion was never accepted, there is nothing to take back.
        if !mark(&self.file, false) && self.armed {
            return Err(io::Error::other("the file is still marked for deletion"));
        }
        rename(&self.file, &self.destination)?;
        // It is the user's file from here on.
        self.named = true;
        Ok(self.destination.clone())
    }
}

#[cfg(windows)]
impl Drop for Sealed {
    fn drop(&mut self) {
        if !self.named && !mark(&self.file, true) {
            // The empty file stays, without family details.
            let _ = self.file.set_len(0);
        }
    }
}

/// Ask Windows to delete this file when it closes, or take that back. False when it refused.
#[cfg(windows)]
fn mark(file: &fs::File, delete: bool) -> bool {
    #[cfg(test)]
    if fault::refuses(delete) {
        return false;
    }
    crate::export_records::delete_on_close(file, delete)
}

/// Give this file its final name through its handle.
#[cfg(windows)]
fn rename(file: &fs::File, destination: &Path) -> io::Result<()> {
    #[cfg(test)]
    if fault::renames_marked_files() {
        use crate::export_records::delete_on_close;
        assert!(delete_on_close(file, false));
        let renamed = crate::export_records::rename_beside(file, destination);
        assert!(delete_on_close(file, true));
        return renamed;
    }
    crate::export_records::rename_beside(file, destination)
}

/// Drives that refuse `mark`. Only the answer is made up: the file keeps the state that Windows
/// last accepted for it.
#[cfg(all(test, windows))]
pub(super) mod fault {
    use std::cell::Cell;

    #[derive(Clone, Copy, PartialEq)]
    pub(in crate::family_tree) enum Refuse {
        /// Setting the flag, as on a drive that does not support it.
        Setting,
        /// Taking it back, after it was set.
        Clearing,
        Both,
    }
    thread_local!(static REFUSED: Cell<Option<Refuse>> = const { Cell::new(None) });

    pub(super) fn refuses(delete: bool) -> bool {
        REFUSED.get().is_some_and(|refused| {
            refused == Refuse::Both || (refused == Refuse::Setting) == delete
        })
    }
    /// Local NTFS does not rename a file that is marked for deletion, which would hide a missed
    /// refusal. This drive renames it and still deletes it afterwards.
    pub(super) fn renames_marked_files() -> bool {
        REFUSED.get() == Some(Refuse::Clearing)
    }
    /// Applies to this thread until `work` returns.
    pub(in crate::family_tree) fn during<T>(refused: Refuse, work: impl FnOnce() -> T) -> T {
        REFUSED.set(Some(refused));
        let done = work();
        REFUSED.set(None);
        done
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
