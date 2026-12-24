//! Explicit user-initiated file-manager reveal. Never opens the media itself.
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// Checks one consistent snapshot of the saved settings, released on return.
fn check_scope(settings: &Connection, workspace_id: &str, root: &str) -> Result<(), String> {
    let settings = settings
        .unchecked_transaction()
        .map_err(|e| e.to_string())?;
    if workspace_id.is_empty()
        || crate::user_data::setting_from(&settings, "openphoto.activeWorkspace")?.as_deref()
            != Some(workspace_id)
    {
        return Err("The workspace changed; select the file again".into());
    }
    if !crate::user_data::workspace_roots_from(&settings, workspace_id)?
        .iter()
        .any(|saved| saved == root)
    {
        return Err("Choose a file in a saved workspace folder".into());
    }
    Ok(())
}

fn resolve_with(
    settings: &Connection,
    workspace_id: &str,
    root: &str,
    path: &str,
    admit: impl FnOnce(&str, &str) -> Result<PathBuf, String>,
) -> Result<PathBuf, String> {
    check_scope(settings, workspace_id, root)?;
    let file = admit(root, path)?;
    // File checks can be slow on network folders and run without a settings lock,
    // so reject a selection whose workspace changed in the meantime.
    check_scope(settings, workspace_id, root)?;
    Ok(file)
}

fn resolve(
    settings: &Connection,
    workspace_id: &str,
    root: &str,
    path: &str,
) -> Result<PathBuf, String> {
    // Existing canonical path, supported-media, and private vault checks.
    resolve_with(settings, workspace_id, root, path, crate::safe_media_path)
}

/// Converts a canonical path for the Windows shell, which rejects `\\?\` paths.
/// Only drive and UNC forms have an equivalent; other forms are returned unchanged.
/// Names that ordinary Windows path parsing would reinterpret are refused, because
/// the converted path could then select a different file.
#[cfg(windows)]
fn shell_path(canonical: &Path) -> Result<PathBuf, String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    const SEPARATOR: u16 = b'\\' as u16;
    // Includes the terminating NUL.
    const MAX_PATH: usize = 260;

    let wide: Vec<u16> = canonical.as_os_str().encode_wide().collect();
    let verbatim: Vec<u16> = r"\\?\".encode_utf16().collect();
    let Some(rest) = wide.strip_prefix(verbatim.as_slice()) else {
        return Ok(canonical.to_path_buf());
    };
    let is_ascii = |unit: u16, expected: u8| {
        u8::try_from(unit).is_ok_and(|unit| unit.eq_ignore_ascii_case(&expected))
    };
    let (mut converted, names) = match rest {
        [u, n, c, SEPARATOR, names @ ..]
            if is_ascii(*u, b'U') && is_ascii(*n, b'N') && is_ascii(*c, b'C') =>
        {
            (vec![SEPARATOR, SEPARATOR], names)
        }
        [drive, colon, SEPARATOR, names @ ..]
            if u8::try_from(*drive).is_ok_and(|drive| drive.is_ascii_alphabetic())
                && is_ascii(*colon, b':') =>
        {
            (vec![*drive, *colon, SEPARATOR], names)
        }
        _ => return Ok(canonical.to_path_buf()),
    };
    if names
        .split(|unit| *unit == SEPARATOR)
        .any(changes_meaning_without_prefix)
    {
        return Err(
            "File Explorer cannot safely show this file because its name or a folder name is \
             reserved by Windows or ends with a dot or space"
                .into(),
        );
    }
    converted.extend_from_slice(names);
    if converted.len() >= MAX_PATH {
        return Err("The file path is too long for File Explorer to show its location".into());
    }
    Ok(OsString::from_wide(&converted).into())
}

#[cfg(not(windows))]
fn shell_path(canonical: &Path) -> Result<PathBuf, String> {
    Ok(canonical.to_path_buf())
}

/// True when a path component is only literal behind the `\\?\` prefix.
#[cfg(windows)]
fn changes_meaning_without_prefix(name: &[u16]) -> bool {
    let any_of = |unit: u16, set: &[u8]| set.iter().any(|byte| unit == u16::from(*byte));
    // Empty names collapse, and trailing dots or spaces are trimmed. This also covers
    // "." and "..", including a "." server that would name the device namespace.
    if name.last().is_none_or(|last| any_of(*last, b". ")) {
        return true;
    }
    // "/" becomes a separator, and a "?" server would form another verbatim prefix.
    if name.iter().any(|unit| any_of(*unit, b"/?")) {
        return true;
    }
    // Device names stay reserved with any extension, stream or padding: "NUL .jpg".
    let stem = name
        .split(|unit| any_of(*unit, b".:"))
        .next()
        .unwrap_or_default();
    let stem = String::from_utf16_lossy(stem).to_ascii_uppercase();
    let stem = stem.trim_end_matches(' ');
    if matches!(stem, "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") {
        return true;
    }
    stem.strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|port| {
            let mut port = port.chars();
            matches!(port.next(), Some('1'..='9' | '¹' | '²' | '³')) && port.next().is_none()
        })
}

#[tauri::command]
pub async fn reveal_file_location(
    workspace_id: String,
    root: String,
    path: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        // The settings are rechecked immediately before dispatch, but not locked while
        // Explorer responds: a slow folder would make concurrent settings saves time out.
        // A later workspace change only leaves Explorer showing the file the user chose.
        let file = resolve(&crate::user_data::database()?, &workspace_id, &root, &path)?;
        opener::reveal(shell_path(&file)?)
            .map_err(|e| format!("Unable to open the file location: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;
    #[test]
    fn reveal_admission_uses_saved_workspace_and_canonical_media_scope() {
        let folder = crate::tests::temp_root();
        let library = folder.join("library");
        std::fs::create_dir(&library).unwrap();
        let photo = library.join("family space, # 世界.jpg");
        let nested = library.join("another folder");
        std::fs::create_dir(&nested).unwrap();
        let namesake = nested.join(photo.file_name().unwrap());
        std::fs::write(&namesake, b"other fixture").unwrap();
        let outside = folder.join("outside.jpg");
        let unsupported = library.join("not-media.txt");
        for path in [&photo, &outside, &unsupported] {
            std::fs::write(path, b"disposable fixture").unwrap();
        }
        let root = library.to_str().unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT NOT NULL);
            INSERT INTO user_data VALUES('openphoto.activeWorkspace','family');",
        )
        .unwrap();
        let workspaces = serde_json::json!([{"id":"family","roots":[root]},
            {"id":"other","roots":[folder.to_str().unwrap()]}]);
        db.execute(
            "INSERT INTO user_data VALUES('openphoto.workspaces',?1)",
            params![workspaces.to_string()],
        )
        .unwrap();
        assert_eq!(
            resolve(&db, "family", root, photo.to_str().unwrap()).unwrap(),
            std::fs::canonicalize(&photo).unwrap()
        );
        assert!(resolve(
            &db,
            "other",
            folder.to_str().unwrap(),
            outside.to_str().unwrap()
        )
        .is_err());
        assert!(resolve(
            &db,
            "family",
            folder.to_str().unwrap(),
            outside.to_str().unwrap()
        )
        .is_err());
        assert!(resolve(&db, "family", root, outside.to_str().unwrap()).is_err());
        assert!(resolve(&db, "family", root, unsupported.to_str().unwrap()).is_err());
        assert!(resolve(
            &db,
            "family",
            root,
            library.join("missing.jpg").to_str().unwrap()
        )
        .is_err());
        assert_eq!(
            resolve(&db, "family", root, namesake.to_str().unwrap()).unwrap(),
            std::fs::canonicalize(&namesake).unwrap()
        );
        assert_eq!(std::fs::read(&photo).unwrap(), b"disposable fixture");
        // A missing original must never redirect to a file with the same name.
        std::fs::rename(&nested, library.join("moved")).unwrap();
        assert!(resolve(&db, "family", root, namesake.to_str().unwrap()).is_err());
        assert_eq!(
            resolve(&db, "family", root, photo.to_str().unwrap()).unwrap(),
            std::fs::canonicalize(&photo).unwrap()
        );
        std::fs::rename(&library, folder.join("moved library")).unwrap();
        assert!(resolve(&db, "family", root, photo.to_str().unwrap()).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn reveal_file_checks_hold_no_settings_lock_and_reject_a_workspace_change() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            r#"CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT NOT NULL);
            INSERT INTO user_data VALUES('openphoto.activeWorkspace','family');
            INSERT INTO user_data VALUES('openphoto.workspaces',
                '[{"id":"family","roots":["library"]}]');"#,
        )
        .unwrap();
        let admitted = PathBuf::from("photo.jpg");
        let unchanged = resolve_with(&db, "family", "library", "photo.jpg", |_, _| {
            assert!(db.is_autocommit());
            Ok(admitted.clone())
        });
        assert_eq!(unchanged.unwrap(), admitted);
        assert!(db.is_autocommit());
        let changed = resolve_with(&db, "family", "library", "photo.jpg", |_, _| {
            db.execute(
                "UPDATE user_data SET value='other' WHERE key='openphoto.activeWorkspace'",
                [],
            )
            .unwrap();
            Ok(admitted.clone())
        });
        assert_eq!(
            changed.unwrap_err(),
            "The workspace changed; select the file again"
        );
    }

    #[cfg(windows)]
    #[test]
    fn shell_path_converts_drive_and_unc_forms() {
        for (canonical, expected) in [
            (r"\\?\C:\Photos\one.jpg", r"C:\Photos\one.jpg"),
            (
                r"\\?\d:\My Photos\family space, # 世界 📷.jpg",
                r"d:\My Photos\family space, # 世界 📷.jpg",
            ),
            (
                r"\\?\UNC\server\Shared Photos\été\one.jpg",
                r"\\server\Shared Photos\été\one.jpg",
            ),
            (r"\\?\unc\server\share\one.jpg", r"\\server\share\one.jpg"),
            // Near misses of the refused names are ordinary files.
            (
                r"\\?\C:\.hidden\ console\COM10.v1..2\nul-1.jpg",
                r"C:\.hidden\ console\COM10.v1..2\nul-1.jpg",
            ),
        ] {
            // Compare the raw text: Path equality can treat different spellings as equal.
            assert_eq!(
                shell_path(Path::new(canonical)).unwrap().as_os_str(),
                expected,
                "{canonical}"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn shell_path_preserves_non_unicode_names() {
        use std::ffi::OsString;
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let wide = |prefix: &str| -> Vec<u16> {
            let mut path: Vec<u16> = prefix.encode_utf16().collect();
            path.push(0xD800);
            path.extend(".jpg".encode_utf16());
            path
        };
        let canonical = PathBuf::from(OsString::from_wide(&wide(r"\\?\C:\Photos\")));
        let converted = shell_path(&canonical).unwrap();
        assert_eq!(
            converted.as_os_str().encode_wide().collect::<Vec<_>>(),
            wide(r"C:\Photos\")
        );
    }

    #[cfg(windows)]
    #[test]
    fn shell_path_leaves_other_forms_unconverted() {
        for path in [
            r"\\?\Volume{00000000-0000-0000-0000-000000000000}\one.jpg",
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\one.jpg",
            r"\\?\C:one.jpg",
            r"\\.\C:\one.jpg",
            r"C:\Photos\one.jpg",
            r"\\server\share\one.jpg",
        ] {
            assert_eq!(shell_path(Path::new(path)).unwrap().as_os_str(), path);
        }
    }

    #[cfg(windows)]
    #[test]
    fn shell_path_refuses_names_that_would_select_another_file() {
        for names in [
            r"trip.\one.jpg",
            r"trip \one.jpg",
            "one.jpg.",
            "one.jpg ",
            r"..\one.jpg",
            r"trip\\one.jpg",
            "trip/one.jpg",
            "NUL.jpg",
            "nul .jpg",
            "con.tar.jpg",
            r"aux\one.jpg",
            "Com1.jpg",
            "LPT².jpg",
            "CONIN$.jpg",
        ] {
            for prefix in [r"\\?\C:\Photos\", r"\\?\UNC\server\share\"] {
                let path = format!("{prefix}{names}");
                let error = shell_path(Path::new(&path)).expect_err(&path);
                assert!(error.contains("cannot safely show"), "{path}: {error}");
            }
        }
        // These servers would turn the result into a device or verbatim path.
        for path in [r"\\?\UNC\.\C:\one.jpg", r"\\?\UNC\?\C:\one.jpg"] {
            assert!(shell_path(Path::new(path)).is_err(), "{path}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn shell_path_refuses_paths_over_the_windows_limit() {
        // Lengths count UTF-16 units of the converted path, without the NUL.
        for (prefix, converted_prefix) in [
            (r"\\?\C:\", r"C:\"),
            (r"\\?\UNC\server\share\", r"\\server\share\"),
        ] {
            let name = |length: usize| "é".repeat(length - converted_prefix.len() - 4) + ".jpg";
            let longest = shell_path(Path::new(&format!("{prefix}{}", name(259)))).unwrap();
            assert_eq!(
                longest.as_os_str(),
                format!("{converted_prefix}{}", name(259)).as_str()
            );
            let error = shell_path(Path::new(&format!("{prefix}{}", name(260)))).unwrap_err();
            assert!(error.contains("too long"), "{error}");
        }
    }

    /// Uses the same shell lookup as opener, without opening an Explorer window.
    #[cfg(windows)]
    #[test]
    fn windows_shell_accepts_a_converted_canonical_path() {
        use std::ffi::{c_void, OsString};
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        #[link(name = "shell32")]
        extern "system" {
            fn ILCreateFromPathW(path: *const u16) -> *mut c_void;
            fn ILFree(item: *const c_void);
            fn SHGetPathFromIDListW(item: *const c_void, path: *mut u16) -> i32;
        }
        #[link(name = "ole32")]
        extern "system" {
            fn CoInitializeEx(reserved: *const c_void, model: u32) -> i32;
            fn CoUninitialize();
        }

        let folder = crate::tests::temp_root();
        let photo = folder.join("family space, # 世界.jpg");
        std::fs::write(&photo, b"x").unwrap();
        let canonical = std::fs::canonicalize(&photo).unwrap();
        let converted = shell_path(&canonical).unwrap();
        assert_ne!(converted.as_os_str(), canonical.as_os_str());

        // COM is initialized per thread, so use a dedicated one as opener does.
        let selected = std::thread::spawn(move || {
            let mut wide: Vec<u16> = converted.as_os_str().encode_wide().collect();
            wide.push(0);
            let mut buffer = [0u16; 260];
            // SAFETY: the input is NUL-terminated, the output holds MAX_PATH units, and
            // the item list is used only when non-null and freed once.
            let found = unsafe {
                assert!(CoInitializeEx(std::ptr::null(), 0) >= 0);
                let item = ILCreateFromPathW(wide.as_ptr());
                let found = !item.is_null() && SHGetPathFromIDListW(item, buffer.as_mut_ptr()) != 0;
                if !item.is_null() {
                    ILFree(item);
                }
                CoUninitialize();
                found
            };
            found.then(|| {
                let end = buffer.iter().position(|unit| *unit == 0).unwrap();
                PathBuf::from(OsString::from_wide(&buffer[..end]))
            })
        })
        .join()
        .unwrap()
        .expect("the Windows shell rejected the converted path");
        assert_eq!(std::fs::canonicalize(selected).unwrap(), canonical);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
