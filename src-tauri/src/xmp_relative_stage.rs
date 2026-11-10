//! Current-process creator continuity, not persisted historical ownership proof.
use super::relative_file::{self, Mode};
use std::{
    fs::File,
    os::windows::{fs::MetadataExt, io::AsRawHandle},
};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT,
};
fn open(parent: &File, name: &str, id: i64, mode: Mode) -> Result<File, String> {
    if name.len() > 128 || !crate::xmp_staging_inventory::matches_operation(name, id) {
        return Err("Unsafe staging filename; file was not opened".into());
    }
    let file = relative_file::open(parent, &name.encode_utf16().collect::<Vec<_>>(), mode)?;
    recheck(&file)?;
    Ok(file)
}
pub(super) fn recheck(file: &File) -> Result<(), String> {
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if metadata.file_attributes() & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY) != 0 {
        return Err("Staging leaf is linked or not an ordinary file".into());
    }
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // SAFETY: file is live and success initializes the exact supplied structure.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: successful initialization was checked above.
    if unsafe { info.assume_init() }.nNumberOfLinks != 1 {
        return Err("Staging leaf has aliases; access refused".into());
    }
    Ok(())
}
pub(super) fn create(parent: &File, name: &str, id: i64) -> Result<File, String> {
    open(parent, name, id, Mode::StageCreate)
}
pub(super) fn pin_created(
    parent: &File,
    name: &str,
    id: i64,
    created: &File,
) -> Result<File, String> {
    let pin = open(parent, name, id, Mode::StagePin)?;
    if super::identity(created)? != super::identity(&pin)? {
        return Err("Staging identity changed before creator pin; publication refused".into());
    }
    Ok(pin)
}
pub(super) fn reopen(parent: &File, name: &str, id: i64) -> Result<File, String> {
    open(parent, name, id, Mode::StageReopen)
}
pub(super) fn inspect(parent: &File, name: &str, id: i64) -> Result<File, String> {
    open(parent, name, id, Mode::StageInspect)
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
    const NAME: &str = ".openphoto-xmp-123-7-456.tmp";
    #[test]
    fn inspection_has_no_write_or_delete_rights_and_denies_competing_writers() {
        let f = Fixture::new();
        fs::write(f.0.join(NAME), b"candidate").unwrap();
        let parent = parent(&f.0);
        let mut reader = inspect(&parent, NAME, 7).unwrap();
        assert!(reader.write_all(b"changed").is_err());
        assert!(reader.set_len(0).is_err());
        assert!(
            super::super::rename_owned_no_replace(&reader, &f.0.join("renamed.tmp"), &parent)
                .is_err()
        );
        assert!(fs::OpenOptions::new()
            .write(true)
            .open(f.0.join(NAME))
            .is_err());
        assert!(fs::rename(f.0.join(NAME), f.0.join("foreign-rename.tmp")).is_err());
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"candidate");
    }
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "openphoto-stage-creator-{}",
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
    fn creation_is_exclusive_in_the_retained_directory_even_after_path_replacement() {
        let f = Fixture::new();
        let selected = f.0.join("selected");
        fs::create_dir(&selected).unwrap();
        let pinned = parent(&selected);
        let old = f.0.join("old");
        fs::rename(&selected, &old).unwrap();
        fs::create_dir(&selected).unwrap();
        fs::write(selected.join(NAME), b"foreign file").unwrap();
        let mut created = create(&pinned, NAME, 7).unwrap();
        created.write_all(b"our stage").unwrap();
        assert!(create(&pinned, NAME, 7).is_err());
        drop(created);
        assert_eq!(fs::read(old.join(NAME)).unwrap(), b"our stage");
        assert_eq!(fs::read(selected.join(NAME)).unwrap(), b"foreign file");
    }
    #[test]
    fn metadata_pin_retains_creator_identity_without_data_read_or_write_rights() {
        let f = Fixture::new();
        let pinned = parent(&f.0);
        let mut created = create(&pinned, NAME, 7).unwrap();
        let mut pin = pin_created(&pinned, NAME, 7, &created).unwrap();
        created.write_all(b"candidate").unwrap();
        created.sync_all().unwrap();
        let id = super::super::identity(&created).unwrap();
        let mut byte = [0];
        assert!(pin.read(&mut byte).is_err());
        assert!(pin.write_all(b"changed").is_err());
        assert!(pin.set_len(0).is_err());
        drop(created);
        let mut immutable = reopen(&pinned, NAME, 7).unwrap();
        assert_eq!(super::super::identity(&immutable).unwrap(), id);
        assert_eq!(super::super::identity(&pin).unwrap(), id);
        let mut bytes = Vec::new();
        immutable.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"candidate");
        assert!(immutable.write_all(b"changed").is_err());
        assert!(immutable.set_len(0).is_err());
    }
    #[test]
    fn replacement_before_pin_is_refused_and_preserves_both_files() {
        let f = Fixture::new();
        let pinned = parent(&f.0);
        let mut created = create(&pinned, NAME, 7).unwrap();
        created.write_all(b"owned").unwrap();
        let old = f.0.join("owned.tmp");
        fs::rename(f.0.join(NAME), &old).unwrap();
        fs::write(f.0.join(NAME), b"foreign").unwrap();
        assert!(pin_created(&pinned, NAME, 7, &created)
            .unwrap_err()
            .contains("identity changed"));
        drop(created);
        assert_eq!(fs::read(old).unwrap(), b"owned");
        assert_eq!(fs::read(f.0.join(NAME)).unwrap(), b"foreign");
    }
    #[test]
    fn replacement_during_handoff_cannot_become_the_retained_creator_object() {
        let f = Fixture::new();
        let pinned = parent(&f.0);
        let mut created = create(&pinned, NAME, 7).unwrap();
        created.write_all(b"candidate").unwrap();
        let pin = pin_created(&pinned, NAME, 7, &created).unwrap();
        let original = super::super::identity(&pin).unwrap();
        drop(created);
        let old = f.0.join("owned.tmp");
        fs::rename(f.0.join(NAME), &old).unwrap();
        fs::write(f.0.join(NAME), b"candidate").unwrap();
        let replacement = reopen(&pinned, NAME, 7).unwrap();
        assert_ne!(super::super::identity(&replacement).unwrap(), original);
        assert_eq!(super::super::identity(&pin).unwrap(), original);
    }
    #[test]
    fn preexisting_writer_after_creator_release_prevents_immutable_reopen() {
        let f = Fixture::new();
        let pinned = parent(&f.0);
        let created = create(&pinned, NAME, 7).unwrap();
        let pin = pin_created(&pinned, NAME, 7, &created).unwrap();
        drop(created);
        let writer = fs::OpenOptions::new()
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .open(f.0.join(NAME))
            .unwrap();
        assert!(reopen(&pinned, NAME, 7).is_err());
        drop(writer);
        assert!(reopen(&pinned, NAME, 7).is_ok());
        drop(pin);
    }
    #[test]
    fn unsafe_names_missing_leaves_and_aliases_never_become_owned_stages() {
        let f = Fixture::new();
        let pinned = parent(&f.0);
        for name in [
            "",
            "../photo.jpg",
            ".openphoto-xmp-123-8-456.tmp",
            ".openphoto-xmp-0-7-456.tmp",
            ".openphoto-xmp-123-7-456:stream.tmp",
        ] {
            assert!(create(&pinned, name, 7).is_err());
        }
        assert!(reopen(&pinned, NAME, 7).is_err());
        assert_eq!(fs::read_dir(&f.0).unwrap().count(), 0);
        let created = create(&pinned, NAME, 7).unwrap();
        fs::hard_link(f.0.join(NAME), f.0.join("alias.tmp")).unwrap();
        assert!(pin_created(&pinned, NAME, 7, &created).is_err());
        drop(created);
        assert!(reopen(&pinned, NAME, 7).is_err());
        assert_eq!(fs::read_dir(&f.0).unwrap().count(), 2);
    }
}
