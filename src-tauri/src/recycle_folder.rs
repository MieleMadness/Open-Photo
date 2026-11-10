//! Current selected-root observations only; never open stored journal locations.
use super::*;

pub(crate) struct FolderObservation {
    #[cfg(windows)]
    identity: Identity,
    #[cfg(windows)]
    held: File,
}
impl FolderObservation {
    pub(crate) fn observe(path: &Path) -> Result<Option<Self>, String> {
        Self::observe_with(path, false)
    }
    pub(crate) fn observe_parent(path: &Path) -> Result<Option<Self>, String> {
        Self::observe_with(path, true)
    }
    fn observe_with(path: &Path, attributes_only: bool) -> Result<Option<Self>, String> {
        #[cfg(windows)]
        {
            let held = open_with(path, attributes_only)?;
            let identity = identity_kind(&held, true)?;
            let observed = Self { identity, held };
            observed.recheck(path)?;
            Ok(Some(observed))
        }
        #[cfg(not(windows))]
        {
            let _ = (path, attributes_only);
            Ok(None)
        }
    }
    pub(crate) fn recorded_xmp_identity(&self) -> Option<String> {
        #[cfg(windows)]
        {
            crate::xmp_transactions::identity(&self.held).ok()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
    pub(crate) fn recheck(&self, path: &Path) -> Result<(), String> {
        #[cfg(windows)]
        {
            let held = identity_kind(&self.held, true)?;
            let current = identity_kind(&open_with(path, true)?, true)?;
            // Directory link counts can change with child entries. Only the
            // retained object identity is compared; no directory is enumerated.
            if [held, current]
                .iter()
                .any(|id| id.volume != self.identity.volume || id.file != self.identity.file)
            {
                return Err("Selected folder identity changed during review; check again".into());
            }
        }
        #[cfg(not(windows))]
        let _ = path;
        Ok(())
    }
}

#[cfg(windows)]
#[cfg(test)]
fn open(path: &Path) -> Result<File, String> {
    open_with(path, false)
}
#[cfg(windows)]
fn open_with(path: &Path, attributes_only: bool) -> Result<File, String> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let mut options = std::fs::OpenOptions::new();
    options
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
    if attributes_only {
        options.access_mode(FILE_READ_ATTRIBUTES);
    }
    let file = options
        .open(path)
        .map_err(|e| format!("Selected folder observation is unavailable: {e}"))?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("Selected folder is linked or not an ordinary directory".into());
    }
    Ok(file)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;
    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "openphoto-folder-observation-{}",
                crate::video_project::id()
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    #[test]
    fn stable_folder_observation_preserves_entries_and_uses_writer_identity_format() {
        let f = Fixture::new();
        fs::write(f.0.join("source.jpg"), b"synthetic original").unwrap();
        let folder = FolderObservation::observe(&f.0).unwrap().unwrap();
        assert_eq!(
            folder.recorded_xmp_identity(),
            Some(crate::xmp_transactions::identity(&open(&f.0).unwrap()).unwrap())
        );
        folder.recheck(&f.0).unwrap();
        assert_eq!(
            fs::read(f.0.join("source.jpg")).unwrap(),
            b"synthetic original"
        );
        assert_eq!(fs::read_dir(&f.0).unwrap().count(), 1);
    }
    #[test]
    fn replacing_folder_is_detected_even_when_an_original_is_moved_into_its_old_path() {
        let f = Fixture::new();
        let root = f.0.join("selected");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("source.jpg"), b"synthetic original").unwrap();
        let source = super::super::read(&root.join("source.jpg"), 100, || Ok(())).unwrap();
        let folder = FolderObservation::observe(&root).unwrap().unwrap();
        let retained = f.0.join("retained");
        let moved_source = f.0.join("moved.jpg");
        // Windows refuses an ancestor rename while a descendant remains open.
        // Moving the shared-delete source first permits the actual race.
        fs::rename(root.join("source.jpg"), &moved_source).unwrap();
        fs::rename(&root, &retained).unwrap();
        fs::create_dir(&root).unwrap();
        fs::rename(&moved_source, root.join("source.jpg")).unwrap();
        source.recheck(&root.join("source.jpg")).unwrap();
        assert!(folder
            .recheck(&root)
            .unwrap_err()
            .contains("folder identity changed"));
        assert_eq!(
            fs::read(root.join("source.jpg")).unwrap(),
            b"synthetic original"
        );
    }
    #[test]
    fn child_changes_do_not_pretend_the_root_object_was_replaced() {
        let f = Fixture::new();
        let folder = FolderObservation::observe(&f.0).unwrap().unwrap();
        fs::write(f.0.join("other.txt"), b"unrelated").unwrap();
        fs::create_dir(f.0.join("child")).unwrap();
        folder.recheck(&f.0).unwrap();
        fs::remove_dir(f.0.join("child")).unwrap();
        folder.recheck(&f.0).unwrap();
    }
    #[test]
    fn files_missing_paths_and_junctions_never_become_ordinary_folder_observations() {
        let f = Fixture::new();
        let file = f.0.join("source.jpg");
        fs::write(&file, b"sentinel").unwrap();
        assert!(FolderObservation::observe(&file).is_err());
        assert!(FolderObservation::observe(&f.0.join("missing")).is_err());
        let target = f.0.join("target");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("sentinel"), b"preserved").unwrap();
        let link = f.0.join("linked");
        let output = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(FolderObservation::observe(&link).is_err());
        assert_eq!(fs::read(target.join("sentinel")).unwrap(), b"preserved");
        fs::remove_dir(&link).unwrap();
    }
    #[test]
    fn dropping_observation_releases_the_directory_handle() {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
        let f = Fixture::new();
        let folder = FolderObservation::observe(&f.0).unwrap().unwrap();
        let exclusive = || {
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
                .open(&f.0)
        };
        assert!(exclusive().is_err());
        drop(folder);
        assert!(exclusive().is_ok());
    }
}
