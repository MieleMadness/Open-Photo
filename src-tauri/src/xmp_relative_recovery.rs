//! Existing recovery leaf validation; parent-relative I/O uses bounded native modes.
use std::fs::File;

fn leaf(name: &str, id: i64) -> Result<Vec<u16>, String> {
    if id <= 0 {
        return Err("Invalid recovery operation; file was not opened".into());
    }
    let prefix = format!(".openphoto-xmp-original-{id}-");
    let pid = name
        .strip_prefix(&prefix)
        .and_then(|s| s.strip_suffix(".bak"))
        .ok_or("Unrecognized recovery filename; it has not been opened")?;
    if pid.is_empty() || pid.len() > 20 || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Unsafe recovery filename; it has not been opened".into());
    }
    Ok(name.encode_utf16().collect())
}

pub(super) fn open(parent: &File, name: &str, id: i64, for_restore: bool) -> Result<File, String> {
    let units = leaf(name, id)?;
    let mode = if for_restore {
        super::relative_file::Mode::RecoveryRestore
    } else {
        super::relative_file::Mode::RecoveryInspect
    };
    super::relative_file::open(parent, &units, mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{Read, Write},
        os::windows::fs::OpenOptionsExt,
        path::{Path, PathBuf},
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    const NAME: &str = ".openphoto-xmp-original-7-42.bak";
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "openphoto-relative-recovery-{}",
                crate::video_project::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn parent(path: &Path) -> File {
        fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
            .unwrap()
    }
    #[test]
    fn relative_open_uses_retained_parent_after_old_path_is_replaced() {
        let f = Fixture::new();
        let selected = f.0.join("selected");
        fs::create_dir(&selected).unwrap();
        fs::write(selected.join(NAME), b"retained original").unwrap();
        let pinned = parent(&selected);
        let old = f.0.join("retained");
        fs::rename(&selected, &old).unwrap();
        fs::create_dir(&selected).unwrap();
        fs::write(selected.join(NAME), b"different file").unwrap();
        let mut bytes = Vec::new();
        open(&pinned, NAME, 7, false)
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        assert_eq!(bytes, b"retained original");
        assert_eq!(fs::read(selected.join(NAME)).unwrap(), b"different file");
        assert_eq!(fs::read(old.join(NAME)).unwrap(), b"retained original");
    }
    #[test]
    fn missing_leaf_never_creates_a_file_and_invalid_names_never_open() {
        let f = Fixture::new();
        let pinned = parent(&f.0);
        assert!(open(&pinned, NAME, 7, false).is_err());
        assert!(!f.0.join(NAME).exists());
        for name in [
            "",
            "../saved.bak",
            "C:\\saved.bak",
            ".openphoto-xmp-original-8-42.bak",
            ".openphoto-xmp-original-7-.bak",
            ".openphoto-xmp-original-7-42:stream.bak",
            ".openphoto-xmp-original-7-4/2.bak",
            ".openphoto-xmp-original-7-42\0.bak",
            ".openphoto-xmp-original-7-123456789012345678901.bak",
        ] {
            assert!(open(&pinned, name, 7, false).is_err());
        }
        assert!(open(&pinned, NAME, 0, false).is_err());
        assert!(open(&pinned, NAME, -7, false).is_err());
        assert_eq!(fs::read_dir(&f.0).unwrap().count(), 0);
    }
    #[test]
    fn inspection_and_restore_handles_cannot_write_or_truncate_and_do_not_delete_on_close() {
        let f = Fixture::new();
        fs::write(f.0.join(NAME), b"original bytes").unwrap();
        let pinned = parent(&f.0);
        for restore in [false, true] {
            let mut file = open(&pinned, NAME, 7, restore).unwrap();
            assert!(file.write_all(b"changed").is_err());
            assert!(file.set_len(0).is_err());
            drop(file);
            assert_eq!(fs::read(f.0.join(NAME)).unwrap(), b"original bytes");
        }
    }
    #[test]
    fn preexisting_writer_prevents_protected_read_without_mutating_original() {
        let f = Fixture::new();
        fs::write(f.0.join(NAME), b"original bytes").unwrap();
        let pinned = parent(&f.0);
        let writer = fs::OpenOptions::new()
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .open(f.0.join(NAME))
            .unwrap();
        assert!(open(&pinned, NAME, 7, false).is_err());
        drop(writer);
        assert!(open(&pinned, NAME, 7, false).is_ok());
        assert_eq!(fs::read(f.0.join(NAME)).unwrap(), b"original bytes");
    }
    #[test]
    fn retained_recovery_read_refuses_external_writes_and_renames_until_released() {
        let f = Fixture::new();
        let path = f.0.join(NAME);
        fs::write(&path, b"original bytes").unwrap();
        let pinned = parent(&f.0);
        let held = open(&pinned, NAME, 7, false).unwrap();
        assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
        assert!(fs::rename(&path, f.0.join("other.bak")).is_err());
        drop(held);
        fs::rename(&path, f.0.join("other.bak")).unwrap();
        assert_eq!(fs::read(f.0.join("other.bak")).unwrap(), b"original bytes");
    }
    #[test]
    fn directories_and_file_parent_handles_are_refused() {
        let f = Fixture::new();
        fs::create_dir(f.0.join(NAME)).unwrap();
        let pinned = parent(&f.0);
        assert!(open(&pinned, NAME, 7, false).is_err());
        let ordinary = f.0.join("ordinary.txt");
        fs::write(&ordinary, b"preserved").unwrap();
        assert!(open(&File::open(&ordinary).unwrap(), NAME, 7, false).is_err());
        assert_eq!(fs::read(ordinary).unwrap(), b"preserved");
    }
    #[test]
    fn junction_leaf_and_junction_parent_do_not_redirect_recovery_reads() {
        let f = Fixture::new();
        let target = f.0.join("target");
        fs::create_dir(&target).unwrap();
        fs::write(target.join(NAME), b"outside original").unwrap();
        for (name, is_parent) in [(NAME, false), ("linked-parent", true)] {
            let link = f.0.join(name);
            let output = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(&target)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            let pinned = parent(if is_parent { &link } else { &f.0 });
            assert!(open(&pinned, NAME, 7, false).is_err());
            drop(pinned);
            fs::remove_dir(link).unwrap();
        }
        assert_eq!(fs::read(target.join(NAME)).unwrap(), b"outside original");
    }
}
