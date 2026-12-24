//! Bounded native access policies for single XMP leaves in an owned parent.
//! Callers still validate operation-specific names and retain authorized guards.
use std::{
    fs::File,
    os::windows::{
        fs::MetadataExt,
        io::{AsRawHandle, FromRawHandle},
    },
};
use windows_sys::{
    Wdk::{
        Foundation::OBJECT_ATTRIBUTES,
        Storage::FileSystem::{
            NtCreateFile, FILE_CREATE, FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_REPARSE_POINT,
            FILE_SYNCHRONOUS_IO_NONALERT, FILE_WRITE_THROUGH,
        },
    },
    Win32::{
        Foundation::{
            RtlNtStatusToDosError, INVALID_HANDLE_VALUE, OBJ_CASE_INSENSITIVE, UNICODE_STRING,
        },
        Storage::FileSystem::{
            DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
            FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
            SYNCHRONIZE,
        },
        System::IO::IO_STATUS_BLOCK,
    },
};

#[derive(Clone, Copy)]
pub(super) enum Mode {
    RecoveryInspect,
    RecoveryRestore,
    StageCreate,
    StagePin,
    StageReopen,
    StageInspect,
}
pub(super) fn open(parent: &File, units: &[u16], mode: Mode) -> Result<File, String> {
    if units.is_empty()
        || units.len() > 128
        || units == [46]
        || units == [46, 46]
        || !units.iter().all(|u| {
            u8::try_from(*u).is_ok_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        })
    {
        return Err("Unsafe relative XMP filename; file was not opened".into());
    }
    let metadata = parent.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("Pinned XMP parent is linked or not an ordinary directory".into());
    }
    let (access, share, disposition) = match mode {
        Mode::RecoveryInspect | Mode::StageInspect => {
            (FILE_GENERIC_READ, FILE_SHARE_READ, FILE_OPEN)
        }
        Mode::RecoveryRestore => (FILE_GENERIC_READ | DELETE, FILE_SHARE_READ, FILE_OPEN),
        Mode::StageCreate => (
            FILE_GENERIC_READ | FILE_GENERIC_WRITE | DELETE,
            FILE_SHARE_READ | FILE_SHARE_DELETE,
            FILE_CREATE,
        ),
        Mode::StagePin => (
            FILE_READ_ATTRIBUTES | SYNCHRONIZE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            FILE_OPEN,
        ),
        Mode::StageReopen => (
            FILE_GENERIC_READ | DELETE,
            FILE_SHARE_READ | FILE_SHARE_DELETE,
            FILE_OPEN,
        ),
    };
    // These two handles are later renamed. CreateFileW documents that a
    // write-through request makes NTFS flush a resulting rename; this is the
    // native form of FILE_FLAG_WRITE_THROUGH. Storage hardware may still cache.
    let durability = match mode {
        Mode::RecoveryRestore | Mode::StageReopen => FILE_WRITE_THROUGH,
        _ => 0,
    };
    let length: u16 = std::mem::size_of_val(units)
        .try_into()
        .map_err(|_| "XMP filename is too long")?;
    let unicode = UNICODE_STRING {
        Length: length,
        MaximumLength: length,
        Buffer: units.as_ptr().cast_mut(),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: std::mem::size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &unicode,
        Attributes: OBJ_CASE_INSENSITIVE,
        SecurityDescriptor: std::ptr::null(),
        SecurityQualityOfService: std::ptr::null(),
    };
    let mut io = IO_STATUS_BLOCK::default();
    let mut handle = std::ptr::null_mut();
    // SAFETY: parent, counted Unicode buffer and structs stay live for this
    // synchronous call. The input buffer is not modified by NtCreateFile.
    // Only bounded FILE_OPEN/FILE_CREATE policies exist; no overwrite mode.
    let status = unsafe {
        NtCreateFile(
            &mut handle,
            access,
            &attributes,
            &mut io,
            std::ptr::null(),
            0,
            share,
            disposition,
            FILE_NON_DIRECTORY_FILE
                | FILE_OPEN_REPARSE_POINT
                | FILE_SYNCHRONOUS_IO_NONALERT
                | durability,
            std::ptr::null(),
            0,
        )
    };
    if status < 0 {
        // SAFETY: converting the returned NTSTATUS accesses no caller memory.
        let code = unsafe { RtlNtStatusToDosError(status) };
        return Err(format!(
            "XMP file could not be opened in its pinned parent: {}",
            std::io::Error::from_raw_os_error(code as i32)
        ));
    }
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err("XMP open returned no valid file handle".into());
    }
    // SAFETY: success returned a fresh owned synchronous file handle.
    Ok(unsafe { File::from_raw_handle(handle) })
}
