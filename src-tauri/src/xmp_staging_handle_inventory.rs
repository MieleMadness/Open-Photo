//! Enumerate metadata in the caller's retained, authorized parent. No leaf opens.
use super::{matches_operation, StagingEntry, StagingInventory};
use std::{
    fs::File,
    mem::offset_of,
    os::windows::{fs::MetadataExt, io::AsRawHandle},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_NO_MORE_FILES},
    Storage::FileSystem::{
        FileIdBothDirectoryInfo, FileIdBothDirectoryRestartInfo, GetFileInformationByHandleEx,
        FILE_ATTRIBUTE_DEVICE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_ID_BOTH_DIR_INFO,
    },
};

const BUFFER_BYTES: usize = 64 * 1024;
const MAX_QUERIES: usize = 64;
const NAME: usize = offset_of!(FILE_ID_BOTH_DIR_INFO, FileName);
const INVALID: &str = "Invalid staging directory metadata; inventory is incomplete";

pub(crate) fn inspect(parent: &File, id: i64) -> StagingInventory {
    inspect_limited(parent, id, 4096, 20, MAX_QUERIES)
}
fn inspect_limited(
    parent: &File,
    id: i64,
    scan_limit: usize,
    match_limit: usize,
    queries: usize,
) -> StagingInventory {
    let mut out = StagingInventory::default();
    let result = (|| -> Result<(), String> {
        if id <= 0 {
            return Err("Invalid operation; staging filenames were not inspected".into());
        }
        let metadata = parent.metadata().map_err(|e| e.to_string())?;
        if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err("Staging parent is linked or not an ordinary directory".into());
        }
        // u64 storage supplies the API's required 8-byte buffer alignment.
        let mut storage = vec![0u64; BUFFER_BYTES / 8];
        let mut scanned = 0;
        for query in 0..queries.min(MAX_QUERIES) {
            storage.fill(0);
            let class = if query == 0 {
                FileIdBothDirectoryRestartInfo
            } else {
                FileIdBothDirectoryInfo
            };
            // SAFETY: the parent remains owned by the caller; the initialized,
            // aligned buffer is writable for exactly BUFFER_BYTES bytes.
            if unsafe {
                GetFileInformationByHandleEx(
                    parent.as_raw_handle(),
                    class,
                    storage.as_mut_ptr().cast(),
                    BUFFER_BYTES as u32,
                )
            } == 0
            {
                // SAFETY: read immediately after the failed Windows call.
                let error = unsafe { GetLastError() };
                if error == ERROR_NO_MORE_FILES {
                    return Ok(());
                }
                return Err(format!(
                    "Could not enumerate pinned staging parent: {}",
                    std::io::Error::from_raw_os_error(error as i32)
                ));
            }
            // SAFETY: u64 storage has BUFFER_BYTES initialized, contiguous bytes;
            // no mutable reference or API call overlaps this immutable view.
            let bytes =
                unsafe { std::slice::from_raw_parts(storage.as_ptr().cast::<u8>(), BUFFER_BYTES) };
            if batch(bytes, id, &mut scanned, scan_limit, match_limit, &mut out)? {
                return Ok(());
            }
        }
        Err("Staging metadata query budget reached; inventory is incomplete".into())
    })();
    if let Err(error) = result {
        out.error = Some(error);
        out.truncated = true;
    }
    out.entries.sort_by(|a, b| a.name.cmp(&b.name));
    out
}
fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let raw = bytes.get(offset..offset + 4).ok_or(INVALID)?;
    Ok(u32::from_le_bytes(raw.try_into().map_err(|_| INVALID)?))
}
fn batch(
    bytes: &[u8],
    id: i64,
    scanned: &mut usize,
    scan_limit: usize,
    match_limit: usize,
    out: &mut StagingInventory,
) -> Result<bool, String> {
    let mut offset = 0;
    loop {
        let record = bytes
            .get(offset..)
            .filter(|b| b.len() >= NAME)
            .ok_or(INVALID)?;
        let next = u32_at(record, offset_of!(FILE_ID_BOTH_DIR_INFO, NextEntryOffset))? as usize;
        let record = if next == 0 {
            record
        } else {
            if next < NAME || !next.is_multiple_of(8) {
                return Err(INVALID.into());
            }
            record.get(..next).ok_or(INVALID)?
        };
        let length = u32_at(record, offset_of!(FILE_ID_BOTH_DIR_INFO, FileNameLength))? as usize;
        if length == 0 || !length.is_multiple_of(2) {
            return Err(INVALID.into());
        }
        let name = record
            .get(NAME..NAME.checked_add(length).ok_or(INVALID)?)
            .ok_or(INVALID)?;
        if name != [b'.', 0] && name != [b'.', 0, b'.', 0] {
            if *scanned >= scan_limit {
                out.truncated = true;
                return Ok(true);
            }
            *scanned += 1;
            // Valid modern names are short ASCII. Skip other names without
            // allocating arbitrary directory-entry strings or decoding surrogates.
            let units = name.as_chunks::<2>().0;
            let text = if name.len() <= 256 && units.iter().all(|u| u[1] == 0 && u[0].is_ascii()) {
                Some(units.iter().map(|u| u[0] as char).collect::<String>())
            } else {
                None
            };
            if let Some(name) = text.filter(|name| matches_operation(name, id)) {
                if out.entries.iter().any(|entry| entry.name == name) {
                    return Err("Staging directory changed or repeated a name; refresh the incomplete inventory".into());
                }
                if out.entries.len() >= match_limit {
                    out.truncated = true;
                    return Ok(true);
                }
                let attributes = u32_at(record, offset_of!(FILE_ID_BOTH_DIR_INFO, FileAttributes))?;
                let kind = if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    "link"
                } else if attributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
                    "directory"
                } else if attributes & FILE_ATTRIBUTE_DEVICE != 0 {
                    "other"
                } else {
                    "file"
                };
                let size = if kind == "file" {
                    let start = offset_of!(FILE_ID_BOTH_DIR_INFO, EndOfFile);
                    let raw = record.get(start..start + 8).ok_or(INVALID)?;
                    Some(
                        u64::try_from(i64::from_le_bytes(raw.try_into().map_err(|_| INVALID)?))
                            .map_err(|_| INVALID)?,
                    )
                } else {
                    None
                };
                out.entries.push(StagingEntry {
                    name,
                    kind: kind.into(),
                    bytes: size,
                    error: None,
                });
            }
        }
        if next == 0 {
            return Ok(false);
        }
        offset = offset.checked_add(next).ok_or(INVALID)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::Write,
        os::windows::fs::OpenOptionsExt,
        path::{Path, PathBuf},
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    const STAGE: &str = ".openphoto-xmp-123-7-456.tmp";
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "openphoto-staging-handle-{}",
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
    fn enumeration_stays_with_retained_parent_after_its_old_path_is_replaced() {
        let f = Fixture::new();
        let selected = f.0.join("selected");
        fs::create_dir(&selected).unwrap();
        fs::write(selected.join(STAGE), b"retained").unwrap();
        let pinned = parent(&selected);
        let old = f.0.join("old");
        fs::rename(&selected, &old).unwrap();
        fs::create_dir(&selected).unwrap();
        fs::write(selected.join(".openphoto-xmp-999-7-457.tmp"), b"new parent").unwrap();
        let result = inspect(&pinned, 7);
        assert!(!result.truncated, "{:?}", result.error);
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.entries[0].name, STAGE);
        assert_eq!(result.entries[0].bytes, Some(8));
        assert_eq!(
            fs::read(selected.join(".openphoto-xmp-999-7-457.tmp")).unwrap(),
            b"new parent"
        );
    }
    #[test]
    fn metadata_enumeration_does_not_open_locked_stage_contents_or_change_them() {
        let f = Fixture::new();
        let path = f.0.join(STAGE);
        let mut writer = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        writer.write_all(b"in-flight stage").unwrap();
        writer.sync_all().unwrap();
        let pinned = parent(&f.0);
        let result = inspect(&pinned, 7);
        assert!(!result.truncated, "{:?}", result.error);
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.entries[0].kind, "file");
        // Directory metadata may lag an in-flight writer's current byte length.
        assert!(result.entries[0].bytes.is_some());
        drop(writer);
        assert_eq!(fs::read(path).unwrap(), b"in-flight stage");
    }
    #[test]
    fn repeated_inventory_restarts_and_filters_strict_operation_names() {
        let f = Fixture::new();
        for name in [
            STAGE,
            ".openphoto-xmp-0-7-456.tmp",
            ".openphoto-xmp-123-70-456.tmp",
            ".openphoto-xmp-123-7-x.tmp",
            "unrelated.txt",
        ] {
            fs::write(f.0.join(name), b"preserved").unwrap();
        }
        let pinned = parent(&f.0);
        for _ in 0..2 {
            let result = inspect(&pinned, 7);
            assert!(!result.truncated, "{:?}", result.error);
            assert_eq!(result.entries.len(), 1);
            assert_eq!(result.entries[0].name, STAGE);
        }
        assert_eq!(fs::read_dir(&f.0).unwrap().count(), 5);
    }
    #[test]
    fn enumeration_continues_across_multiple_buffers_without_repeating_matches() {
        let f = Fixture::new();
        for n in 0..240 {
            fs::write(
                f.0.join(format!("{n:04}-{}.txt", "x".repeat(120))),
                b"unrelated",
            )
            .unwrap();
        }
        fs::write(f.0.join(STAGE), b"stage").unwrap();
        let result = inspect(&parent(&f.0), 7);
        assert!(!result.truncated, "{:?}", result.error);
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.entries[0].name, STAGE);
        assert_eq!(fs::read_dir(&f.0).unwrap().count(), 241);
    }
    #[test]
    fn entry_match_and_query_budgets_are_explicit_without_deleting_anything() {
        let f = Fixture::new();
        for n in 0..12 {
            fs::write(
                f.0.join(format!(".openphoto-xmp-123-7-{n}.tmp")),
                b"preserved",
            )
            .unwrap();
        }
        let pinned = parent(&f.0);
        let scanned = inspect_limited(&pinned, 7, 3, 20, 64);
        assert!(scanned.truncated);
        assert_eq!(scanned.entries.len(), 3);
        let matched = inspect_limited(&pinned, 7, 4096, 2, 64);
        assert!(matched.truncated);
        assert_eq!(matched.entries.len(), 2);
        let queried = inspect_limited(&pinned, 7, 4096, 20, 1);
        assert!(queried.truncated);
        assert!(queried.error.unwrap().contains("query budget"));
        assert_eq!(fs::read_dir(&f.0).unwrap().count(), 12);
    }
    #[test]
    fn directory_and_junction_candidates_are_reported_without_traversal() {
        let f = Fixture::new();
        fs::create_dir(f.0.join(STAGE)).unwrap();
        let target = f.0.join("target");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("sentinel"), b"outside").unwrap();
        let link = f.0.join(".openphoto-xmp-124-7-457.tmp");
        let output = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let result = inspect(&parent(&f.0), 7);
        assert!(!result.truncated, "{:?}", result.error);
        assert_eq!(result.entries.len(), 2);
        assert!(result
            .entries
            .iter()
            .any(|e| e.kind == "directory" && e.bytes.is_none()));
        assert!(result
            .entries
            .iter()
            .any(|e| e.kind == "link" && e.bytes.is_none()));
        assert_eq!(fs::read(target.join("sentinel")).unwrap(), b"outside");
        fs::remove_dir(link).unwrap();
    }
    #[test]
    fn invalid_operation_and_non_directory_parent_are_never_reported_as_clear() {
        let f = Fixture::new();
        let pinned = parent(&f.0);
        let invalid = inspect(&pinned, 0);
        assert!(invalid.truncated && invalid.error.is_some());
        let path = f.0.join("ordinary.txt");
        fs::write(&path, b"preserved").unwrap();
        let invalid = inspect(&File::open(&path).unwrap(), 7);
        assert!(invalid.truncated && invalid.error.is_some());
        assert_eq!(fs::read(path).unwrap(), b"preserved");
    }
    fn record(name: &[u16], attributes: u32, size: i64) -> Vec<u8> {
        let byte_length = std::mem::size_of_val(name);
        let mut bytes = vec![0; (NAME + byte_length).next_multiple_of(8)];
        let length = byte_length as u32;
        let at = offset_of!(FILE_ID_BOTH_DIR_INFO, FileNameLength);
        bytes[at..at + 4].copy_from_slice(&length.to_le_bytes());
        let at = offset_of!(FILE_ID_BOTH_DIR_INFO, FileAttributes);
        bytes[at..at + 4].copy_from_slice(&attributes.to_le_bytes());
        let at = offset_of!(FILE_ID_BOTH_DIR_INFO, EndOfFile);
        bytes[at..at + 8].copy_from_slice(&size.to_le_bytes());
        for (i, u) in name.iter().enumerate() {
            bytes[NAME + i * 2..NAME + i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        bytes
    }
    #[test]
    fn malformed_directory_record_lengths_offsets_and_negative_sizes_fail_safely() {
        let good = record(&STAGE.encode_utf16().collect::<Vec<_>>(), 0, 5);
        let mut cases = vec![vec![], vec![0; NAME - 1]];
        for (next, length, size) in [
            (1, None, None),
            (u32::MAX, None, None),
            (0, Some(1), None),
            (0, Some(u32::MAX - 1), None),
            (0, None, Some(-1i64)),
        ] {
            let mut data = good.clone();
            data[..4].copy_from_slice(&next.to_le_bytes());
            if let Some(length) = length {
                let at = offset_of!(FILE_ID_BOTH_DIR_INFO, FileNameLength);
                data[at..at + 4].copy_from_slice(&length.to_le_bytes());
            }
            if let Some(size) = size {
                let at = offset_of!(FILE_ID_BOTH_DIR_INFO, EndOfFile);
                data[at..at + 8].copy_from_slice(&size.to_le_bytes());
            }
            cases.push(data);
        }
        for data in cases {
            assert!(batch(&data, 7, &mut 0, 4096, 20, &mut StagingInventory::default()).is_err());
        }
    }
    #[test]
    fn parser_skips_dot_unicode_and_long_names_and_checks_both_link_and_size_metadata() {
        let names = [
            vec![b'.' as u16],
            vec![b'.' as u16, b'.' as u16],
            vec![0xD800],
            vec![b'x' as u16; 129],
            STAGE.encode_utf16().collect(),
        ];
        let mut bytes = Vec::new();
        for (index, name) in names.iter().enumerate() {
            let mut part = record(name, 0, 9);
            if index + 1 < names.len() {
                let next = part.len() as u32;
                part[..4].copy_from_slice(&next.to_le_bytes());
            }
            bytes.extend(part);
        }
        let mut out = StagingInventory::default();
        let mut scanned = 0;
        assert!(!batch(&bytes, 7, &mut scanned, 4096, 20, &mut out).unwrap());
        assert_eq!(scanned, 3);
        assert_eq!(out.entries.len(), 1);
        assert_eq!(out.entries[0].bytes, Some(9));
    }
    #[test]
    fn repeated_candidate_names_are_incomplete_instead_of_distinct_file_claims() {
        let name = STAGE.encode_utf16().collect::<Vec<_>>();
        let mut first = record(&name, 0, 5);
        let next = first.len() as u32;
        first[..4].copy_from_slice(&next.to_le_bytes());
        first.extend(record(&name, 0, 6));
        let mut out = StagingInventory::default();
        assert!(batch(&first, 7, &mut 0, 4096, 20, &mut out)
            .unwrap_err()
            .contains("repeated a name"));
        assert_eq!(out.entries.len(), 1);
    }
}
