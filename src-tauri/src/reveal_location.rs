//! Explicit user-initiated file-manager reveal. Never opens the media itself.
use rusqlite::{Connection, TransactionBehavior};
use std::path::PathBuf;

fn resolve(
    settings: &Connection,
    workspace_id: &str,
    root: &str,
    path: &str,
) -> Result<PathBuf, String> {
    if workspace_id.is_empty()
        || crate::user_data::setting_from(settings, "openphoto.activeWorkspace")?.as_deref()
            != Some(workspace_id)
    {
        return Err("The workspace changed; select the file again".into());
    }
    if !crate::user_data::workspace_roots_from(settings, workspace_id)?
        .iter()
        .any(|saved| saved == root)
    {
        return Err("Choose a file in a saved workspace folder".into());
    }
    // Existing canonical path, supported-media, and private vault checks.
    crate::safe_media_path(root, path)
}

#[tauri::command]
pub async fn reveal_file_location(
    workspace_id: String,
    root: String,
    path: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut settings = crate::user_data::database()?;
        // Reserve the saved-settings writer slot through dispatch, so a concurrent
        // workspace change cannot invalidate the checked selection before reveal.
        let tx = settings
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let file = resolve(&tx, &workspace_id, &root, &path)?;
        opener::reveal(&file).map_err(|e| format!("Unable to open the file location: {e}"))
        // Read-only transaction releases its lock on drop. No user settings are changed.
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
}
