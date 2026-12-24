//! Other names of a selected original. Reads names and attributes only, never contents.
use super::{identity, open_unread, Identity};
use std::path::{Path, PathBuf};

/// More names than this need a separate review.
pub(crate) const MAX_NAMES: usize = 64;

/// The same directory entry under other spellings: the resolved location, which replaces a
/// mapped or substituted drive, and the short (8.3) form. References saved under one of these
/// stop working together with the selected path.
pub(crate) fn spellings(path: &Path) -> Result<Vec<String>, String> {
    let resolved = std::fs::canonicalize(path)
        .map_err(|_| "Selected original location could not be resolved; check again")?;
    let mut found = vec![resolved.to_string_lossy().into_owned()];
    #[cfg(windows)]
    for source in [path, resolved.as_path()] {
        // A volume without short names returns the long form, or an error on some shares.
        found.extend(windows::short(source));
    }
    let given = path.to_string_lossy();
    found.retain(|value| *value != given);
    found.sort();
    found.dedup();
    Ok(found)
}

/// Every hard link of the observed file, or an error when the list cannot be proved complete.
pub(super) fn hard_links(
    path: &Path,
    expected: &Identity,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<Vec<PathBuf>, String> {
    let incomplete = || "Other names of this original could not all be listed".to_string();
    let names = listed(path, check)?;
    if names.len() as u64 != expected.links {
        return Err(incomplete());
    }
    for name in &names {
        check()?;
        // The system returns names relative to a volume, so prove that each one is this file.
        if identity(&open_unread(name).map_err(|_| incomplete())?)? != *expected {
            return Err(incomplete());
        }
    }
    Ok(names)
}

#[cfg(windows)]
use windows::listed;
#[cfg(not(windows))]
fn listed(_: &Path, _: &dyn Fn() -> Result<(), String>) -> Result<Vec<PathBuf>, String> {
    Err("Listing hard links is not supported on this platform".into())
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_HANDLE_EOF, HANDLE, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{
            FindClose, FindFirstFileNameW, FindNextFileNameW, GetShortPathNameW,
        },
    };
    /// Longest path the system returns, in UTF-16 units.
    const MAX_PATH_UNITS: usize = 32_768;

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }
    pub(super) fn short(path: &Path) -> Option<String> {
        let source = wide(path);
        let mut buffer = vec![0u16; MAX_PATH_UNITS];
        // SAFETY: the source is NUL-terminated and the buffer length is exact.
        let length =
            unsafe { GetShortPathNameW(source.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) }
                as usize;
        (length > 0 && length < buffer.len()).then(|| String::from_utf16_lossy(&buffer[..length]))
    }
    struct Search(HANDLE);
    impl Drop for Search {
        fn drop(&mut self) {
            // SAFETY: the handle came from a successful FindFirstFileNameW call.
            unsafe { FindClose(self.0) };
        }
    }
    pub(super) fn listed(
        path: &Path,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Vec<PathBuf>, String> {
        let failed = || "Other names of this original could not be listed".to_string();
        let resolved = std::fs::canonicalize(path).map_err(|_| failed())?;
        let text = resolved.to_str().ok_or_else(failed)?;
        // Names are relative to the volume, so only a local drive gives a full path.
        let drive = text
            .strip_prefix(r"\\?\")
            .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
            .and_then(|rest| rest.get(..2))
            .ok_or_else(failed)?;
        let source = wide(&resolved);
        let mut buffer = vec![0u16; MAX_PATH_UNITS];
        let mut length = buffer.len() as u32;
        // SAFETY: the source is NUL-terminated and the length matches the buffer.
        let handle =
            unsafe { FindFirstFileNameW(source.as_ptr(), 0, &mut length, buffer.as_mut_ptr()) };
        if handle == INVALID_HANDLE_VALUE {
            return Err(failed());
        }
        let search = Search(handle);
        let mut names = vec![];
        loop {
            check()?;
            if names.len() == MAX_NAMES {
                return Err(failed());
            }
            let end = buffer
                .iter()
                .position(|unit| *unit == 0)
                .ok_or_else(failed)?;
            let mut full = std::ffi::OsString::from(drive);
            full.push(std::ffi::OsString::from_wide(&buffer[..end]));
            names.push(PathBuf::from(full));
            length = buffer.len() as u32;
            // SAFETY: the search handle is live and the length matches the buffer.
            if unsafe { FindNextFileNameW(search.0, &mut length, buffer.as_mut_ptr()) } == 0 {
                // SAFETY: reads the calling thread's last error only.
                return if unsafe { GetLastError() } == ERROR_HANDLE_EOF {
                    Ok(names)
                } else {
                    Err(failed())
                };
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn spellings_and_hard_links_all_open_the_selected_file() {
        let root = std::env::temp_dir().join(format!(
            "openphoto-recycle-names-{}",
            crate::video_project::id()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("a long photo name é.jpg");
        fs::write(&path, b"synthetic original").unwrap();
        let link = root.join("another long name.jpg");
        fs::hard_link(&path, &link).unwrap();
        let wanted = identity(&open_unread(&path).unwrap()).unwrap();
        for spelling in spellings(&path).unwrap() {
            let found = identity(&open_unread(Path::new(&spelling)).unwrap()).unwrap();
            assert!(found == wanted, "{spelling}");
        }
        let names = hard_links(&path, &wanted, &|| Ok(())).unwrap();
        assert_eq!(names.len(), 2);
        assert!(names
            .iter()
            .any(|name| name.ends_with("another long name.jpg")));
        // A link added after the observation makes the list unprovable.
        fs::hard_link(&path, root.join("third.jpg")).unwrap();
        assert!(hard_links(&path, &wanted, &|| Ok(())).is_err());
        assert!(hard_links(&path, &wanted, &|| Err("cancelled".into())).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"synthetic original");
        fs::remove_dir_all(&root).unwrap();
    }
}
