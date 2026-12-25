//! Creation records for unfinished exports, so that a crash leaves only files the app can prove
//! it made. A name, an age or an ended process never proves that.
//!
//! The record lives in the app's own data folder. It holds the generated staging name and the
//! identity of the staging file and its folder, but no path, destination name or source.
//! - The exporting process keeps its record open without sharing. Windows releases the record
//!   when that process ends, however it ends, so an open record means an active export.
//! - The next export to the same folder opens the recorded name without sharing, compares that
//!   handle with the record and notes when the file last changed. A later export deletes it
//!   through such a handle if it stayed unchanged for a day. A path is never deleted.
//! - Without a record, or with any difference, the file stays.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Seek, Write},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_INVALID_PARAMETER, GENERIC_READ, GENERIC_WRITE},
    Storage::FileSystem::{
        FileBasicInfo, FileDispositionInfo, FileRemoteProtocolInfo, GetFileInformationByHandleEx,
        GetVolumeInformationByHandleW, SetFileInformationByHandle, DELETE,
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_READONLY,
        FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_BASIC_INFO, FILE_DISPOSITION_INFO,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_REMOTE_PROTOCOL_INFO, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    },
};

/// How long an abandoned file must stay unchanged after it was first found.
pub(crate) const QUIET: Duration = Duration::from_secs(24 * 60 * 60);
/// Records of folders that are never used again are forgotten. Their files stay.
const EXPIRES: Duration = Duration::from_secs(90 * 24 * 60 * 60);
const MAX_RECORDS: usize = 128;
const MAX_RECORD_BYTES: u64 = 1024;
const UNUSUAL: u32 = FILE_ATTRIBUTE_DIRECTORY
    | FILE_ATTRIBUTE_REPARSE_POINT
    | FILE_ATTRIBUTE_READONLY
    | FILE_ATTRIBUTE_OFFLINE
    | FILE_ATTRIBUTE_RECALL_ON_OPEN
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Called by the desktop app only. Tests and tools never touch the user's records.
pub(crate) fn enable() {
    if let Some(base) = dirs::data_local_dir().filter(|base| base.is_absolute()) {
        let _ = ROOT.set(base.join("Open-Photo").join("export-records-v1"));
    }
}
pub(crate) fn root() -> Option<&'static Path> {
    ROOT.get().map(PathBuf::as_path)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectId {
    volume: u64,
    file: [u8; 16],
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    version: u32,
    name: String,
    file: ObjectId,
    created: i64,
    folder: ObjectId,
    /// The file's change time when it was first found abandoned.
    found: Option<i64>,
}

/// The record of one export in progress, held open until the export ends.
pub(crate) struct Record(File);
impl Record {
    /// `file` must be the handle that created `temporary`. Nothing is recorded when the
    /// identity is not dependable, and the export continues without crash cleanup.
    pub(crate) fn create(
        root: &Path,
        folder: &Path,
        temporary: &Path,
        file: &File,
    ) -> Option<Self> {
        let name = temporary.file_name()?.to_str()?.to_owned();
        if !generated(&name) || !dependable(file) {
            return None;
        }
        let basic = basic(file)?;
        let (id, links) = object(file, false)?;
        if links != 1 || basic.CreationTime <= 0 {
            return None;
        }
        let entry = Entry {
            version: 1,
            file: id,
            created: basic.CreationTime,
            folder: folder_id(folder)?,
            found: None,
            name,
        };
        if !root.exists() {
            let base = root.parent()?;
            // Another instance may create either folder first.
            let _ = fs::create_dir(base);
            plain_directory(base)?;
            let _ = fs::create_dir(root);
        }
        let _pinned = plain_directory(root)?;
        if fs::read_dir(root).ok()?.take(MAX_RECORDS).count() == MAX_RECORDS {
            return None;
        }
        let mut held = OpenOptions::new()
            .write(true)
            .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .create_new(true)
            .open(root.join(format!("{}.json", entry.name)))
            .ok()?;
        if write(&mut held, &entry).is_none() {
            delete(&held);
            return None;
        }
        Some(Self(held))
    }
    pub(crate) fn retire(self) {
        delete(&self.0);
    }
}

/// Remove this folder's abandoned exports. Best effort: an export never fails because of it.
pub(crate) fn recover(root: &Path, folder: &Path, quiet: Duration) {
    let (Some(_pinned), Some(here)) = (plain_directory(root), folder_id(folder)) else {
        return;
    };
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.take(2 * MAX_RECORDS).flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name
            .to_str()
            .and_then(|name| name.strip_suffix(".json"))
            .filter(|name| generated(name))
        else {
            continue;
        };
        // Refused while an export, or another app instance's cleanup, holds the record.
        let Some(mut held) = open_record(&entry.path()) else {
            continue;
        };
        let finding = match read(&held, name) {
            Some(record) if record.folder == here => {
                let waited = quiet_for(&held, quiet);
                match examine(folder, &record, waited, quiet) {
                    Finding::First(changed) => {
                        let found = Some(changed);
                        let _ = write(&mut held, &Entry { found, ..record });
                        continue;
                    }
                    finding => finding,
                }
            }
            _ => Finding::Undecided,
        };
        if matches!(finding, Finding::Settled) || quiet_for(&held, EXPIRES) {
            delete(&held);
        }
    }
}

enum Finding {
    /// The record has no further use: its file is gone, or is no longer provably ours.
    Settled,
    /// Our file, seen for the first time since it was abandoned, with its change time.
    First(i64),
    Undecided,
}
/// Only an exact match that nobody changed since it was found is deleted.
fn examine(folder: &Path, record: &Entry, waited: bool, quiet: Duration) -> Finding {
    let file = match OpenOptions::new()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(folder.join(&record.name))
    {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Finding::Settled,
        Err(_) => return Finding::Undecided,
    };
    let (Some(basic), Some((id, links))) = (basic(&file), object(&file, false)) else {
        return Finding::Undecided;
    };
    if id != record.file || basic.CreationTime != record.created {
        return Finding::Settled; // Another file took the name. It is not ours now or later.
    }
    if links != 1 || basic.FileAttributes & UNUSUAL != 0 {
        return Finding::Undecided;
    }
    match record.found {
        None => Finding::First(basic.ChangeTime),
        // Edited or overwritten in place after the crash, so someone may want it.
        Some(found) if found != basic.ChangeTime => Finding::Settled,
        Some(_) if waited && quiet_for(&file, quiet) && delete(&file) => Finding::Settled,
        Some(_) => Finding::Undecided,
    }
}

/// Exactly the names that `StagedOutput` generates: process, nanoseconds and sequence.
fn generated(name: &str) -> bool {
    let Some(rest) = name
        .strip_prefix(".openphoto-")
        .and_then(|rest| rest.strip_suffix(".tmp"))
    else {
        return false;
    };
    let parts: Vec<_> = rest.split('-').collect();
    parts.len() == 3
        && parts[1].len() == 19
        && parts.iter().all(|part| {
            (1..=20).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn open_record(path: &Path) -> Option<File> {
    let file = OpenOptions::new()
        .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let plain = basic(&file)?.FileAttributes & UNUSUAL == 0 && object(&file, false)?.1 == 1;
    plain.then_some(file)
}
/// A write cut short leaves a record that no longer parses, so its file is kept.
fn write(held: &mut File, entry: &Entry) -> Option<()> {
    let bytes = serde_json::to_vec(entry).ok()?;
    held.rewind().ok()?;
    held.write_all(&bytes).ok()?;
    held.set_len(bytes.len() as u64).ok()?;
    held.sync_all().ok()
}
fn read(held: &File, name: &str) -> Option<Entry> {
    let mut bytes = vec![];
    held.take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return None;
    }
    let entry: Entry = serde_json::from_slice(&bytes).ok()?;
    (entry.version == 1 && entry.name == name).then_some(entry)
}

/// The directory itself, never a link to one. The handle stops it from being replaced.
fn plain_directory(path: &Path) -> Option<File> {
    let held = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let metadata = held.metadata().ok()?;
    (metadata.is_dir() && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
        .then_some(held)
}
fn folder_id(folder: &Path) -> Option<ObjectId> {
    let held = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(folder)
        .ok()?;
    object(&held, true).map(|(id, _)| id)
}
fn object(file: &File, directory: bool) -> Option<(ObjectId, u64)> {
    let (volume, id, links) = crate::recycle_source::recorded_identity(file, directory).ok()?;
    // All ones is the documented value for "no identity".
    (id != [0xff; 16]).then_some((ObjectId { volume, file: id }, links))
}
fn basic(file: &File) -> Option<FILE_BASIC_INFO> {
    let mut info = FILE_BASIC_INFO::default();
    // SAFETY: the handle is live and the buffer has the exact documented type and size.
    let read = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileBasicInfo,
            (&raw mut info).cast(),
            std::mem::size_of::<FILE_BASIC_INFO>() as u32,
        )
    };
    (read != 0).then_some(info)
}
/// Time since anything about the file changed. An export can carry the source photo's
/// modified time, so that time says nothing here.
fn quiet_for(file: &File, period: Duration) -> bool {
    const UNIX_EPOCH_IN_WINDOWS_TICKS: i128 = 116_444_736_000_000_000;
    let (Some(info), Ok(now)) = (basic(file), SystemTime::now().duration_since(UNIX_EPOCH)) else {
        return false;
    };
    let now = (now.as_nanos() / 100) as i128 + UNIX_EPOCH_IN_WINDOWS_TICKS;
    info.ChangeTime > 0 && now - i128::from(info.ChangeTime) >= (period.as_nanos() / 100) as i128
}
/// File IDs stay the same for a file's lifetime on local NTFS volumes. Other file systems get no records.
fn dependable(file: &File) -> bool {
    let mut system = [0u16; 16];
    let mut remote = std::mem::MaybeUninit::<FILE_REMOTE_PROTOCOL_INFO>::zeroed();
    // SAFETY: the handle is live, every buffer outlives its call and each length is exact.
    unsafe {
        if GetVolumeInformationByHandleW(
            file.as_raw_handle(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            system.as_mut_ptr(),
            system.len() as u32,
        ) == 0
        {
            return false;
        }
        // Windows refuses this question for a local file.
        if GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileRemoteProtocolInfo,
            remote.as_mut_ptr().cast(),
            std::mem::size_of::<FILE_REMOTE_PROTOCOL_INFO>() as u32,
        ) != 0
            || GetLastError() != ERROR_INVALID_PARAMETER
        {
            return false;
        }
    }
    let length = system.iter().position(|unit| *unit == 0).unwrap_or(0);
    String::from_utf16_lossy(&system[..length]) == "NTFS"
}
/// Delete the object behind this handle, whatever its path now refers to.
fn delete(file: &File) -> bool {
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: the handle is live and the buffer has the exact documented type and size.
    unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&raw const disposition).cast(),
            std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
        ) != 0
    }
}

#[cfg(test)]
#[path = "export_records_safety_tests.rs"]
mod safety_tests;
#[cfg(test)]
#[path = "export_records_tests.rs"]
mod tests;
