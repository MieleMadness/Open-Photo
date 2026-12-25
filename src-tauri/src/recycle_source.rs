//! Transient identity observations for cleanup's advisory read, never execution receipts.
use std::{fs::File, path::Path};
#[path = "recycle_folder.rs"]
mod folder;
pub(crate) use folder::FolderObservation;
#[path = "recycle_parents.rs"]
mod parents;
pub(crate) use parents::ParentObservations;
#[path = "recycle_names.rs"]
mod names;
pub(crate) use names::spellings;

#[derive(Debug, PartialEq, Eq)]
struct Identity {
    volume: u64,
    file: [u8; 16],
    links: u64,
}
pub(crate) struct Observation {
    pub(crate) version: String,
    pub(crate) links: u64,
    identity: Identity,
    held: File,
}
impl Observation {
    /// Compare the writer's recorded format through the retained source handle.
    /// A historical ID may be reused; this value is never an authorization token.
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
    /// Every name of this file, including the selected one.
    pub(crate) fn hard_links(
        &self,
        path: &Path,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Vec<std::path::PathBuf>, String> {
        names::hard_links(path, &self.identity, check)
    }
    pub(crate) fn same_file(&self, other: &Self) -> bool {
        self.identity.volume == other.identity.volume && self.identity.file == other.identity.file
    }
    pub(crate) fn recheck(&self, path: &Path) -> Result<(), String> {
        let current = File::open(path).map_err(|e| e.to_string())?;
        if identity(&self.held)? != self.identity || identity(&current)? != self.identity {
            return Err("Selected source identity changed during review; check again".into());
        }
        Ok(())
    }
}

/// Continuity for companions that are reported but never read. The handle asks only
/// for attributes, so cloud files stay online-only and other programs are not blocked.
pub(crate) struct UnreadObservation {
    identity: Identity,
    held: File,
}
impl UnreadObservation {
    pub(crate) fn observe(path: &Path) -> Result<Self, String> {
        let held = open_unread(path)?;
        let identity = identity(&held)?;
        Ok(Self { identity, held })
    }
    pub(crate) fn recheck(&self, path: &Path) -> Result<(), String> {
        if identity(&self.held)? != self.identity || identity(&open_unread(path)?)? != self.identity
        {
            return Err("Companion identity changed during review; check again".into());
        }
        Ok(())
    }
}
#[cfg(windows)]
fn open_unread(path: &Path) -> Result<File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE,
    };
    std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|e| e.to_string())
}
#[cfg(not(windows))]
fn open_unread(path: &Path) -> Result<File, String> {
    File::open(path).map_err(|e| e.to_string())
}

/// Compare two live file handles without exposing a reusable file ID.
#[cfg(windows)]
pub(crate) fn same_open_file(left: &File, right: &File) -> bool {
    matches!((identity(left),identity(right)),(Ok(a),Ok(b)) if a==b)
}

/// Volume, file ID and link count for the app's own creation records. IDs can be reused after
/// a file is deleted, so a caller must also match facts that a new file would not share.
#[cfg(windows)]
pub(crate) fn recorded_identity(
    file: &File,
    directory: bool,
) -> Result<(u64, [u8; 16], u64), String> {
    identity_kind(file, directory).map(|id| (id.volume, id.file, id.links))
}

#[cfg(windows)]
fn identity(file: &File) -> Result<Identity, String> {
    identity_kind(file, false)
}
#[cfg(windows)]
fn identity_kind(file: &File, directory: bool) -> Result<Identity, String> {
    use std::{mem::MaybeUninit, os::windows::io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        FileIdInfo, FileStandardInfo, GetFileInformationByHandleEx, FILE_ID_INFO,
        FILE_STANDARD_INFO,
    };
    let mut id = MaybeUninit::<FILE_ID_INFO>::uninit();
    let mut standard = MaybeUninit::<FILE_STANDARD_INFO>::uninit();
    // SAFETY: the file handle is live and both buffers have the exact documented size.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            id.as_mut_ptr().cast(),
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
    } == 0
    {
        return Err("Physical source identity is unavailable; separate review required".into());
    }
    // SAFETY: the file handle is live; success initializes the supplied standard-info buffer.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileStandardInfo,
            standard.as_mut_ptr().cast(),
            std::mem::size_of::<FILE_STANDARD_INFO>() as u32,
        )
    } == 0
    {
        return Err("Source link information is unavailable; separate review required".into());
    }
    // SAFETY: both successful calls above initialized their respective buffers.
    let (id, standard) = unsafe { (id.assume_init(), standard.assume_init()) };
    if id.VolumeSerialNumber == 0
        || id.FileId.Identifier == [0; 16]
        || standard.NumberOfLinks == 0
        || standard.DeletePending
        || standard.Directory != directory
    {
        return Err("Physical source identity is unresolved; separate review required".into());
    }
    Ok(Identity {
        volume: id.VolumeSerialNumber,
        file: id.FileId.Identifier,
        links: standard.NumberOfLinks.into(),
    })
}

#[cfg(unix)]
fn identity(file: &File) -> Result<Identity, String> {
    use std::os::unix::fs::MetadataExt;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.ino() == 0 || meta.nlink() == 0 {
        return Err("Physical source identity is unresolved; separate review required".into());
    }
    let mut id = [0; 16];
    id[..8].copy_from_slice(&meta.ino().to_le_bytes());
    Ok(Identity {
        volume: meta.dev(),
        file: id,
        links: meta.nlink(),
    })
}
#[cfg(not(any(windows, unix)))]
fn identity(_: &File) -> Result<Identity, String> {
    Err("Physical source identity is unavailable on this platform".into())
}

pub(crate) fn read(
    path: &Path,
    limit: u64,
    mut check: impl FnMut() -> Result<(), String>,
) -> Result<Observation, String> {
    check()?;
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let before = identity(&file)?;
    let version =
        crate::source_version::read_file_limited_cancellable(path, &mut file, limit, &mut check)?;
    check()?;
    let after = identity(&file)?;
    // Retain the original handle while comparing a newly opened path handle. Equal
    // bytes/timestamps in a replacement file cannot establish physical continuity.
    let current = File::open(path).map_err(|e| e.to_string())?;
    let now = identity(&current)?;
    if before != after || before != now {
        return Err(
            "Original identity or hard-link count changed during review; check again".into(),
        );
    }
    check()?;
    Ok(Observation {
        version,
        links: before.links,
        identity: before,
        held: file,
    })
}

#[cfg(all(test, any(windows, unix)))]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};
    struct Fixture {
        root: PathBuf,
        path: PathBuf,
    }
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "openphoto-recycle-identity-{}",
                crate::video_project::id()
            ));
            fs::create_dir(&root).unwrap();
            let path = root.join("source.jpg");
            fs::write(&path, b"synthetic source").unwrap();
            Self { root, path }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
    #[test]
    fn stable_read_preserves_source_version_and_original() {
        let f = Fixture::new();
        let result = read(&f.path, 100, || Ok(())).unwrap();
        assert_eq!(
            result.version,
            crate::source_version::read(&f.path).unwrap()
        );
        assert_eq!(result.links, 1);
        assert_eq!(fs::read(&f.path).unwrap(), b"synthetic source");
    }
    #[test]
    fn retained_observations_recheck_identity_after_other_selected_reads() {
        let f = Fixture::new();
        let first = read(&f.path, 100, || Ok(())).unwrap();
        let copy = f.root.join("copy.jpg");
        fs::copy(&f.path, &copy).unwrap();
        let second = read(&copy, 100, || Ok(())).unwrap();
        assert!(!first.same_file(&second));
        assert!(first.recheck(&f.path).is_ok());
        fs::rename(&f.path, f.root.join("held.jpg")).unwrap();
        fs::rename(&copy, &f.path).unwrap();
        assert!(first.recheck(&f.path).is_err());
    }
    #[test]
    fn retained_hard_link_observations_share_identity_and_detect_later_link_changes() {
        let f = Fixture::new();
        let alias = f.root.join("alias.jpg");
        fs::hard_link(&f.path, &alias).unwrap();
        let first = read(&f.path, 100, || Ok(())).unwrap();
        let second = read(&alias, 100, || Ok(())).unwrap();
        assert!(first.same_file(&second));
        assert!(first.recheck(&f.path).is_ok());
        fs::hard_link(&f.path, f.root.join("later.jpg")).unwrap();
        assert!(first.recheck(&f.path).is_err());
        assert!(second.recheck(&alias).is_err());
    }
    #[test]
    fn equal_content_copies_have_distinct_identity_but_hard_links_share_it() {
        let f = Fixture::new();
        let copy = f.root.join("copy.jpg");
        let alias = f.root.join("alias.jpg");
        fs::copy(&f.path, &copy).unwrap();
        fs::hard_link(&f.path, &alias).unwrap();
        let original = identity(&File::open(&f.path).unwrap()).unwrap();
        let copied = identity(&File::open(copy).unwrap()).unwrap();
        assert_ne!(
            (original.volume, original.file),
            (copied.volume, copied.file)
        );
        assert_eq!(original, identity(&File::open(alias).unwrap()).unwrap());
        assert_eq!(read(&f.path, 100, || Ok(())).unwrap().links, 2);
    }
    #[test]
    fn identical_bytes_and_timestamp_replacement_cannot_pass_the_held_handle_check() {
        let f = Fixture::new();
        let old = f.root.join("held.jpg");
        let next = f.root.join("next.jpg");
        let version = crate::source_version::read(&f.path).unwrap();
        let time = f.path.metadata().unwrap().modified().unwrap();
        fs::copy(&f.path, &next).unwrap();
        File::options()
            .write(true)
            .open(&next)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(time))
            .unwrap();
        let mut calls = 0;
        let error = read(&f.path, 100, || {
            calls += 1;
            if calls == 2 {
                fs::rename(&f.path, &old).unwrap();
                fs::rename(&next, &f.path).unwrap();
            }
            Ok(())
        })
        .err()
        .unwrap();
        assert!(error.contains("identity"));
        assert_eq!(crate::source_version::read(&f.path).unwrap(), version);
        assert_eq!(fs::read(old).unwrap(), b"synthetic source");
    }
    #[test]
    fn adding_a_hard_link_during_read_invalidates_the_observation() {
        let f = Fixture::new();
        let mut calls = 0;
        let alias = f.root.join("alias.jpg");
        let error = read(&f.path, 100, || {
            calls += 1;
            if calls == 2 {
                fs::hard_link(&f.path, &alias).unwrap();
            }
            Ok(())
        })
        .err()
        .unwrap();
        assert!(error.contains("hard-link count"));
        assert_eq!(fs::read(alias).unwrap(), b"synthetic source");
    }
    #[test]
    fn removing_a_hard_link_during_read_invalidates_the_observation() {
        let f = Fixture::new();
        let alias = f.root.join("alias.jpg");
        fs::hard_link(&f.path, &alias).unwrap();
        let mut calls = 0;
        let error = read(&f.path, 100, || {
            calls += 1;
            if calls == 2 {
                fs::remove_file(&alias).unwrap();
            }
            Ok(())
        })
        .err()
        .unwrap();
        assert!(error.contains("hard-link count"));
        assert_eq!(fs::read(&f.path).unwrap(), b"synthetic source");
    }
    #[test]
    fn cancellation_precedes_open_and_does_not_become_identity_success() {
        let error = read(Path::new("missing-synthetic-identity-source"), 100, || {
            Err("synthetic cancellation".into())
        })
        .err()
        .unwrap();
        assert_eq!(error, "synthetic cancellation");
    }
    #[test]
    fn cancellation_during_read_and_content_budgets_are_preserved() {
        let f = Fixture::new();
        let mut calls = 0;
        assert_eq!(
            read(&f.path, 100, || {
                calls += 1;
                if calls == 3 {
                    Err("synthetic cancellation".into())
                } else {
                    Ok(())
                }
            })
            .err()
            .unwrap(),
            "synthetic cancellation"
        );
        assert!(read(&f.path, 1, || Ok(()))
            .err()
            .unwrap()
            .contains("budget"));
        assert_eq!(fs::read(&f.path).unwrap(), b"synthetic source");
    }
    #[test]
    fn removed_path_cannot_publish_a_successful_observation() {
        let f = Fixture::new();
        let moved = f.root.join("moved.jpg");
        let mut calls = 0;
        assert!(read(&f.path, 100, || {
            calls += 1;
            if calls == 2 {
                fs::rename(&f.path, &moved).unwrap();
            }
            Ok(())
        })
        .is_err());
        assert_eq!(fs::read(moved).unwrap(), b"synthetic source");
    }
}
