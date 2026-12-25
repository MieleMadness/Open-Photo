//! Durable authorization for each admitted startup and image in a manual batch.
use super::{allowed, exclusions_from, normalized};
use crate::user_data::{setting_from, workspace_roots_from};
use rusqlite::Connection;
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

const EXCLUDED: &str = "This folder is excluded from AI indexing";
static POLICY: Mutex<u64> = Mutex::new(0);

/// Serialize in-process policy reads, writes, and final publication. Never hold
/// the guard during admission waits, inference, or source verification.
pub(crate) fn manual_policy_guard() -> Result<MutexGuard<'static, u64>, String> {
    POLICY
        .lock()
        .map_err(|_| "Manual AI policy is unavailable".into())
}

pub(crate) struct ManualPublication(u64);

impl ManualPublication {
    pub(crate) fn queued() -> Result<Self, String> {
        Ok(Self(*manual_policy_guard()?))
    }

    pub(crate) fn require_same_scope(&self, admitted: &Self) -> Result<(), String> {
        if self.0 != admitted.0 {
            return Err("AI workspace policy changed while indexing was queued; retry".into());
        }
        Ok(())
    }

    pub(crate) fn commit<T>(
        self,
        publish: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        self.commit_with(&POLICY, publish)
    }

    fn commit_with<T>(
        self,
        policy: &Mutex<u64>,
        publish: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        // A prepared SQLite write must never wait for a policy update to finish.
        let policy = policy
            .try_lock()
            .map_err(|_| "AI workspace policy is busy; retry indexing".to_string())?;
        if *policy != self.0 {
            return Err("AI workspace policy changed; refresh and retry".into());
        }
        publish()
    }
}

pub(crate) struct ManualBatchPolicy {
    workspace: String,
    settings: Connection,
    queue: Connection,
}

pub(crate) enum ManualImage {
    Allowed(PathBuf, ManualPublication),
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

pub(crate) fn allows_source(path: &str, canonical: &Path, excluded: &[String]) -> bool {
    allowed(path, excluded) && allowed(&canonical.to_string_lossy(), excluded)
}

pub(crate) fn people_scope(
    expected_workspace: Option<&str>,
    roots: &[String],
) -> Result<(Vec<String>, ManualPublication), String> {
    let settings = crate::user_data::database()?;
    let policy = manual_policy_guard()?;
    let workspace = people_workspace(&settings, expected_workspace, roots)?;
    Ok((
        exclusions_from(&super::db()?, &workspace)?,
        ManualPublication(*policy),
    ))
}

fn people_workspace(
    settings: &Connection,
    expected_workspace: Option<&str>,
    roots: &[String],
) -> Result<String, String> {
    let workspace = active_workspace(settings)?;
    if expected_workspace.is_some_and(|expected| expected != workspace) {
        return Err("The active workspace changed; refresh People".into());
    }
    let saved = workspace_roots_from(settings, &workspace)?;
    let saved: std::collections::HashSet<_> = saved.iter().map(|root| normalized(root)).collect();
    if roots.iter().any(|root| !saved.contains(&normalized(root))) {
        return Err("These folders are not in the active workspace; refresh People".into());
    }
    Ok(workspace)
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

    fn exclusions_for_current_scope(
        &self,
        root: &str,
    ) -> Result<(Vec<String>, ManualPublication), String> {
        let policy = manual_policy_guard()?;
        if active_workspace(&self.settings)? != self.workspace {
            return Err("The active workspace changed during AI indexing".into());
        }
        require_root(&self.settings, &self.workspace, root)?;
        Ok((
            exclusions_from(&self.queue, &self.workspace)?,
            ManualPublication(*policy),
        ))
    }

    fn check_startup(&self, root: &str) -> Result<(), String> {
        if !allowed(root, &self.exclusions_for_current_scope(root)?.0) {
            return Err(EXCLUDED.into());
        }
        Ok(())
    }

    pub(crate) fn image(&self, root: &str, path: &str) -> ManualImage {
        let canonical = match crate::safe_media_path(root, path) {
            Ok(source) => source,
            Err(error) => return ManualImage::Rejected(error),
        };
        let (excluded, publication) = match self.exclusions_for_current_scope(root) {
            Ok(scope) => scope,
            Err(error) => return ManualImage::Stop(error),
        };
        if !allows_source(path, &canonical, &excluded) {
            return ManualImage::Rejected(EXCLUDED.into());
        }
        ManualImage::Allowed(canonical, publication)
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
            ManualImage::Allowed(_, _)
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
            ManualImage::Allowed(_, _)
        ));
        policy
            .queue
            .execute("DELETE FROM exclusions WHERE workspace='one'", [])
            .unwrap();
        assert!(matches!(
            policy.image(root, path.to_str().unwrap()),
            ManualImage::Allowed(_, _)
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

    #[test]
    fn obsolete_or_busy_policy_rolls_back_prepared_writes_and_current_policy_commits() {
        let policy = Mutex::new(2);
        assert!(ManualPublication(1)
            .require_same_scope(&ManualPublication(2))
            .is_err());
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE cache(value INTEGER); INSERT INTO cache VALUES(1)")
            .unwrap();
        let store = |tx: rusqlite::Transaction<'_>, revision| {
            tx.execute("INSERT INTO cache VALUES(2)", []).unwrap();
            ManualPublication(revision)
                .commit_with(&policy, || tx.commit().map_err(|e| e.to_string()))
        };
        assert!(store(db.transaction().unwrap(), 1)
            .unwrap_err()
            .contains("changed"));
        let busy = policy.lock().unwrap();
        assert!(store(db.transaction().unwrap(), 2)
            .unwrap_err()
            .contains("busy"));
        drop(busy);
        assert!(db.is_autocommit());
        let count = |db: &Connection| {
            db.query_row("SELECT COUNT(*) FROM cache", [], |row| {
                row.get::<_, usize>(0)
            })
            .unwrap()
        };
        assert_eq!(count(&db), 1);
        store(db.transaction().unwrap(), 2).unwrap();
        assert_eq!(count(&db), 2);
    }

    #[test]
    fn people_workspace_matches_the_caller_even_when_workspaces_share_roots() {
        let policy = fixture("C:/Fixture");
        let roots = ["c:\\fixture".to_string()];
        assert_eq!(
            people_workspace(&policy.settings, Some("one"), &roots).unwrap(),
            "one"
        );
        assert!(people_workspace(&policy.settings, Some("two"), &roots)
            .unwrap_err()
            .contains("workspace changed"));
        assert!(
            people_workspace(&policy.settings, Some("one"), &["C:/Other".into()])
                .unwrap_err()
                .contains("not in the active workspace")
        );
        // Merges, hides and undo use the same check, also without folders.
        policy
            .settings
            .execute(
                "UPDATE user_data SET value='false' WHERE key='openphoto.ai.optin'",
                [],
            )
            .unwrap();
        for roots in [&roots[..], &[]] {
            assert!(people_workspace(&policy.settings, Some("one"), roots)
                .unwrap_err()
                .contains("Turn local AI on"));
        }
    }
}
