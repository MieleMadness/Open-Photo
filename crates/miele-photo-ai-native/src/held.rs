//! Files that nothing can change while they are open, and read-only memory of them
//! that owns what keeps it valid.
use std::{fs, io, path::Path};

/// An open file, and whether later writers, deletion and renaming are refused.
pub(super) struct Opened {
    file: fs::File,
    held: bool,
}
impl Opened {
    /// With `hold`, refuse changes where the system supports it. Falls back to an
    /// ordinary open if another program already has the file open for writing.
    pub(super) fn open(path: &Path, hold: bool) -> io::Result<Self> {
        #[cfg(windows)]
        if hold {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_SHARE_READ: u32 = 1;
            const ERROR_SHARING_VIOLATION: i32 = 32;
            match fs::OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ)
                .open(path)
            {
                Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => {}
                file => return file.map(|file| Self { file, held: true }),
            }
        }
        let _ = hold;
        fs::File::open(path).map(|file| Self { file, held: false })
    }
    pub(super) fn size(&self) -> io::Result<u64> {
        Ok(self.file.metadata()?.len())
    }
    /// The same open file. None, and closed, if it could still be changed.
    pub(super) fn into_held(self) -> Option<HeldFile> {
        self.held.then_some(HeldFile(self.file))
    }
}
impl io::Read for Opened {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.file.read(buffer)
    }
}

/// Only [`Opened::into_held`] makes one, so the file was opened without write or
/// delete sharing and stays unchanged for as long as this handle or a copy exists.
pub(super) struct HeldFile(
    #[cfg_attr(not(windows), expect(dead_code, reason = "keeps the file open"))] fs::File,
);

/// Part of a held file in read-only memory. Owns the view and a copy of the handle,
/// so the bytes stay mapped and unchanged until the last owner is dropped.
#[cfg(windows)]
pub(super) struct Mapping {
    view: std::ptr::NonNull<u8>,
    /// From the start of the view, which Windows aligns, to the requested offset.
    skip: usize,
    length: usize,
    /// Refuses writers for the whole life of the view.
    _file: fs::File,
}
/// Files cannot be held here, so there is never a mapping.
#[cfg(not(windows))]
pub(super) enum Mapping {}

// SAFETY: the view is never written, belongs to the process and not to a thread, and
// is released only in `drop`, which needs exclusive ownership.
#[cfg(windows)]
unsafe impl Send for Mapping {}
// SAFETY: as above. Shared access only reads.
#[cfg(windows)]
unsafe impl Sync for Mapping {}

#[cfg(windows)]
impl Mapping {
    /// None if the range is empty or outside the file, or if Windows refuses.
    pub(super) fn new(file: &HeldFile, offset: u64, length: usize) -> Option<Self> {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY,
        };
        const GRANULARITY: u64 = 65_536;
        let file = file.0.try_clone().ok()?;
        let end = offset.checked_add(u64::try_from(length).ok()?)?;
        if length == 0 || end > file.metadata().ok()?.len() {
            return None;
        }
        let start = offset / GRANULARITY * GRANULARITY;
        let skip = usize::try_from(offset - start).ok()?;
        let size = length
            .checked_add(skip)
            .filter(|&n| isize::try_from(n).is_ok())?;
        // SAFETY: a live file handle, default security, no name and the file's size.
        let section = unsafe {
            CreateFileMappingW(
                file.as_raw_handle(),
                std::ptr::null(),
                PAGE_READONLY,
                0,
                0,
                std::ptr::null(),
            )
        };
        if section.is_null() {
            return None;
        }
        // SAFETY: a new handle that nothing else owns. A view outlives its handle.
        let section = unsafe { OwnedHandle::from_raw_handle(section) };
        // SAFETY: a live section handle. Windows checks the range and picks the place.
        let view = unsafe {
            MapViewOfFile(
                section.as_raw_handle(),
                FILE_MAP_READ,
                (start >> 32) as u32,
                start as u32,
                size,
            )
        };
        Some(Self {
            view: std::ptr::NonNull::new(view.Value.cast())?,
            skip,
            length,
            _file: file,
        })
    }
    pub(super) fn bytes(&self) -> &[u8] {
        // SAFETY: `new` mapped `skip + length` readable bytes, at most isize::MAX.
        // They stay mapped until `drop`, which the returned borrow prevents. The held
        // file refuses writers and the view is read-only, so they never change.
        unsafe { std::slice::from_raw_parts(self.view.as_ptr().add(self.skip), self.length) }
    }
}
#[cfg(windows)]
impl Drop for Mapping {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Memory::{UnmapViewOfFile, MEMORY_MAPPED_VIEW_ADDRESS};
        // SAFETY: the address from `MapViewOfFile`, released once, with no borrows left.
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                Value: self.view.as_ptr().cast(),
            });
        }
    }
}
#[cfg(not(windows))]
impl Mapping {
    pub(super) fn new(_: &HeldFile, _: u64, _: usize) -> Option<Self> {
        None
    }
    pub(super) fn bytes(&self) -> &[u8] {
        match *self {}
    }
}

/// A generated file of at most 1 MiB, deleted at the end.
#[cfg(all(test, windows))]
pub(super) struct Generated(pub(super) std::path::PathBuf);
#[cfg(all(test, windows))]
impl Generated {
    pub(super) fn new(name: &str, bytes: &[u8]) -> Self {
        assert!(bytes.len() <= 1 << 20);
        let name = format!("miele-held-{name}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::write(&path, bytes).unwrap();
        Self(path)
    }
    pub(super) fn held(&self) -> HeldFile {
        Opened::open(&self.0, true).unwrap().into_held().unwrap()
    }
    pub(super) fn writable(&self) -> bool {
        fs::OpenOptions::new().write(true).open(&self.0).is_ok()
    }
}
#[cfg(all(test, windows))]
impl Drop for Generated {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_mapping_alone_keeps_its_bytes_and_refuses_changes() {
        let data: Vec<u8> = (0..300_000_u32).map(|i| (i % 251) as u8).collect();
        let file = Generated::new("mapping", &data);
        let held = file.held();
        // Before, at, and after a 64 KiB boundary, and up to the last byte.
        for (offset, length) in [(0, 1), (65_535, 2), (65_536, 9), (70_001, 229_999)] {
            let mapping = Mapping::new(&held, offset as u64, length).unwrap();
            assert_eq!(mapping.bytes(), &data[offset..offset + length]);
        }
        let mapping = Mapping::new(&held, 70_001, 100_000).unwrap();
        drop(held);
        assert!(!file.writable());
        assert!(fs::remove_file(&file.0).is_err());
        assert!(fs::rename(&file.0, file.0.with_extension("moved")).is_err());
        assert_eq!(mapping.bytes(), &data[70_001..170_001]);
        drop(mapping);
        assert!(file.writable());
    }

    #[test]
    fn ranges_outside_the_file_are_refused() {
        let file = Generated::new("ranges", &[7; 100]);
        let held = file.held();
        for (offset, length) in [
            (0, 0),
            (0, 101),
            (100, 1),
            (99, 2),
            (u64::MAX, 1),
            (1, usize::MAX),
        ] {
            assert!(Mapping::new(&held, offset, length).is_none());
        }
    }

    #[test]
    fn a_file_that_could_change_is_never_held() {
        let file = Generated::new("writer", &[7; 100]);
        assert!(Opened::open(&file.0, false).unwrap().into_held().is_none());
        let writer = fs::OpenOptions::new().write(true).open(&file.0).unwrap();
        assert!(Opened::open(&file.0, true).unwrap().into_held().is_none());
        drop(writer);
        assert!(Opened::open(&file.0, true).unwrap().into_held().is_some());
    }
}
