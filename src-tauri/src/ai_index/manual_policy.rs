//! Durable authorization for each admitted startup and image in a manual batch.
use super::{allowed, exclusions_from, normalized};
use crate::user_data::{setting_from, workspace_roots_from};
use rusqlite::Connection;
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

const EXCLUDED: &str = "This folder is excluded from AI indexing";

/// Serialize in-process policy reads with preference and exclusion writes. Never
/// hold this guard across inference admission, source I/O or cache publication.
pub(crate) fn manual_policy_guard() -> Result<MutexGuard<'static, ()>, String> {
    static POLICY: Mutex<()> = Mutex::new(());
    POLICY
        .lock()
        .map_err(|_| "Manual AI policy is unavailable".into())
}

pub(crate) struct ManualBatchPolicy {
    workspace: String,
    settings: Connection,
    queue: Connection,
}

pub(crate) enum ManualImage {
    Allowed(PathBuf),
    Rejected(String),
    Stop(String),
}

fn active_workspace(settings: &Connection) -> Result<String, String> {
    if setting_from(settings, "openphoto.ai.optin")?.as_deref() != Some("true") {
        return Err("Turn local AI on before indexing".into());
    }
    setting_from(settings, "openphoto.activeWorkspace")?.ok_or("Choose a workspace".into())
}

fn require_root(settings: &Connection, workspace: &str, root: &str) -> Result<(), String> {
    let roots = workspace_roots_from(settings, workspace)?;
    if !roots
        .iter()
        .any(|saved| normalized(saved) == normalized(root))
    {
        return Err("This folder is not in the active workspace".into());
    }
    Ok(())
}

fn allows_source(path: &str, canonical: &Path, excluded: &[String]) -> bool {
    allowed(path, excluded) && allowed(&canonical.to_string_lossy(), excluded)
}

impl ManualBatchPolicy {
    pub(crate) fn capture_workspace(root: &str, paths: &[String]) -> Result<String, String> {
        let settings = crate::user_data::database()?;
        let (workspace, excluded) = {
            let _policy = manual_policy_guard()?;
            let workspace = active_workspace(&settings)?;
            require_root(&settings, &workspace, root)?;
            let excluded = exclusions_from(&super::db()?, &workspace)?;
            (workspace, excluded)
        };
        for path in paths {
            let canonical = crate::safe_media_path(root, path)?;
            if !allows_source(path, &canonical, &excluded) {
                return Err(EXCLUDED.into());
            }
        }
        Ok(workspace)
    }

    pub(crate) fn start(workspace: String, root: &str) -> Result<Self, String> {
        let policy = Self {
            workspace,
            settings: crate::user_data::database()?,
            queue: super::db()?,
        };
        policy.check_startup(root)?;
        Ok(policy)
    }

    fn exclusions_for_current_scope(&self, root: &str) -> Result<Vec<String>, String> {
        let _policy = manual_policy_guard()?;
        if active_workspace(&self.settings)? != self.workspace {
            return Err("The active workspace changed during AI indexing".into());
        }
        require_root(&self.settings, &self.workspace, root)?;
        exclusions_from(&self.queue, &self.workspace)
    }

    fn check_startup(&self, root: &str) -> Result<(), String> {
        if !allowed(root, &self.exclusions_for_current_scope(root)?) {
            return Err(EXCLUDED.into());
        }
        Ok(())
    }

    pub(crate) fn image(&self, root: &str, path: &str) -> ManualImage {
        let canonical = match crate::safe_media_path(root, path) {
            Ok(source) => source,
            Err(error) => return ManualImage::Rejected(error),
        };
        let excluded = match self.exclusions_for_current_scope(root) {
            Ok(excluded) => excluded,
            Err(error) => return ManualImage::Stop(error),
        };
        if !allows_source(path, &canonical, &excluded) {
            return ManualImage::Rejected(EXCLUDED.into());
        }
        ManualImage::Allowed(canonical)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;

    fn fixture(root: &str) -> ManualBatchPolicy {
        let settings = Connection::open_in_memory().unwrap();
        settings
            .execute_batch("CREATE TABLE user_data(key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .unwrap();
        let workspaces = serde_json::json!([
            {"id": "one", "roots": [root]},
            {"id": "two", "root": root}
        ]);
        settings
            .execute(
                "INSERT INTO user_data VALUES
                 ('openphoto.ai.optin','true'),
                 ('openphoto.activeWorkspace','one'),
                 ('openphoto.workspaces',?1)",
                [workspaces.to_string()],
            )
            .unwrap();
        let queue = Connection::open_in_memory().unwrap();
        super::super::initialize(&queue).unwrap();
        ManualBatchPolicy {
            workspace: "one".into(),
            settings,
            queue,
        }
    }

    #[test]
    fn refreshed_startup_denies_opt_out_root_removal_and_workspace_switch() {
        let root = "C:/Fixture";
        let policy = fixture(root);
        assert!(policy.check_startup(root).is_ok());

        policy
            .settings
            .execute(
                "UPDATE user_data SET value='false' WHERE key='openphoto.ai.optin'",
                [],
            )
            .unwrap();
        assert!(policy
            .check_startup(root)
            .unwrap_err()
            .contains("Turn local AI on"));
        policy
            .settings
            .execute(
                "UPDATE user_data SET value='true' WHERE key='openphoto.ai.optin'",
                [],
            )
            .unwrap();

        policy
            .settings
            .execute(
                "UPDATE user_data SET value='two' WHERE key='openphoto.activeWorkspace'",
                [],
            )
            .unwrap();
        assert!(policy
            .check_startup(root)
            .unwrap_err()
            .contains("workspace changed"));
        policy
            .settings
            .execute(
                "UPDATE user_data SET value='one' WHERE key='openphoto.activeWorkspace'",
                [],
            )
            .unwrap();

        policy
            .settings
            .execute(
                "UPDATE user_data SET value=?1 WHERE key='openphoto.workspaces'",
                [r#"[{"id":"one","roots":["C:/Other"]}]"#],
            )
            .unwrap();
        assert!(policy
            .check_startup(root)
            .unwrap_err()
            .contains("not in the active workspace"));
        assert!(policy.settings.is_autocommit());
        assert!(policy.queue.is_autocommit());
    }

    #[test]
    fn later_images_use_current_exclusions_and_current_workspace() {
        let temporary = crate::tests::temp_root();
        let excluded = temporary.join("excluded");
        std::fs::create_dir(&excluded).unwrap();
        let path = excluded.join("photo.jpg");
        let other = temporary.join("other.jpg");
        std::fs::write(&path, b"generated").unwrap();
        std::fs::write(&other, b"generated").unwrap();
        let root = temporary.to_str().unwrap();
        let policy = fixture(root);
        assert!(matches!(
            policy.image(root, path.to_str().unwrap()),
            ManualImage::Allowed(_)
        ));

        policy
            .queue
            .execute(
                "INSERT INTO exclusions VALUES('one',?1)",
                params![excluded.to_str().unwrap()],
            )
            .unwrap();
        assert!(
            matches!(policy.image(root, path.to_str().unwrap()), ManualImage::Rejected(error) if error == EXCLUDED)
        );
        assert!(matches!(
            policy.image(root, other.to_str().unwrap()),
            ManualImage::Allowed(_)
        ));
        policy
            .queue
            .execute("DELETE FROM exclusions WHERE workspace='one'", [])
            .unwrap();
        assert!(matches!(
            policy.image(root, path.to_str().unwrap()),
            ManualImage::Allowed(_)
        ));

        policy
            .settings
            .execute(
                "UPDATE user_data SET value='two' WHERE key='openphoto.activeWorkspace'",
                [],
            )
            .unwrap();
        assert!(matches!(
            policy.image(root, other.to_str().unwrap()),
            ManualImage::Stop(_)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), b"generated");
        assert_eq!(std::fs::read(&other).unwrap(), b"generated");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(other).unwrap();
        std::fs::remove_dir(excluded).unwrap();
        std::fs::remove_dir(temporary).unwrap();
    }

    #[test]
    fn source_policy_checks_both_the_requested_and_canonical_path() {
        let excluded = vec!["C:/Fixture/excluded".into()];
        let safe = "C:/Fixture/alias/photo.jpg";
        let blocked = "C:/Fixture/excluded/photo.jpg";
        assert!(!allows_source(safe, Path::new(blocked), &excluded));
        assert!(!allows_source(blocked, Path::new(safe), &excluded));
        assert!(allows_source(safe, Path::new(safe), &excluded));
    }
}
