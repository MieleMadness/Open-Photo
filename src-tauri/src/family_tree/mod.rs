//! Native genealogy storage. The module is test-gated while recovery and installed
//! workspace isolation are evaluated. Its schema has no health or AI fields.
use crate::user_data::{setting_from, workspace_roots_from};
use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::time::Duration;

const APPLICATION_ID: i64 = 0x4f504654; // OPFT
const SCHEMA_VERSION: i64 = 2;
const ARCHIVE_PERSONS: &str =
    "ALTER TABLE persons ADD COLUMN archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1));";

struct WorkspaceScope<'a> {
    settings: &'a Connection,
    id: String,
    generation: u64,
    settings_version: i64,
}

impl<'a> WorkspaceScope<'a> {
    fn active(settings: &Connection) -> Result<String, String> {
        let id = setting_from(settings, "openphoto.activeWorkspace")?
            .filter(|id| !id.is_empty())
            .ok_or("Choose a saved workspace before opening Family Tree")?;
        workspace_roots_from(settings, &id)?;
        Ok(id)
    }

    /// `expected` is the workspace the request was issued for. The caller's view
    /// may be older than the saved settings.
    fn admit(settings: &'a Connection, expected: &str) -> Result<Self, String> {
        let policy = crate::ai_index::manual_policy_guard()?;
        let version = settings_version(settings)?;
        let scope = Self {
            settings,
            id: Self::active(settings)?,
            generation: *policy,
            settings_version: version,
        };
        if settings_version(settings)? != version {
            return Err("The saved workspace changed. Reopen Family Tree.".into());
        }
        if scope.id != expected {
            return Err("This request belongs to another workspace. Reopen Family Tree.".into());
        }
        Ok(scope)
    }

    fn publish<T>(&self, tx: Transaction<'_>, value: T) -> Result<T, String> {
        self.publish_checked(|| {
            tx.commit().map_err(|error| error.to_string())?;
            Ok(value)
        })
    }

    fn publish_checked<T>(&self, publish: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let policy = crate::ai_index::manual_policy_guard()?;
        if *policy != self.generation {
            return Err("The active workspace changed. Reopen Family Tree.".into());
        }
        // Hold the SQLite settings writer slot during the final check and commit.
        let settings_guard =
            Transaction::new_unchecked(self.settings, TransactionBehavior::Immediate)
                .map_err(|error| error.to_string())?;
        if settings_version(&settings_guard)? != self.settings_version
            || Self::active(&settings_guard)? != self.id
        {
            return Err("The active workspace changed. Reopen Family Tree.".into());
        }
        publish()
    }
}

fn settings_version(settings: &Connection) -> Result<i64, String> {
    // Keep this observation on one connection so external commits remain
    // detectable even if the previous workspace was selected again.
    settings
        .pragma_query_value(None, "data_version", |row| row.get(0))
        .map_err(|error| error.to_string())
}

fn configure(db: &Connection) -> rusqlite::Result<()> {
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA trusted_schema=OFF;")
}

fn migrate(db: &mut Connection, scope: &WorkspaceScope) -> Result<(), String> {
    configure(db).map_err(|error| error.to_string())?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    migrate_schema(&tx, scope).map_err(|error| error.to_string())?;
    scope.publish(tx, ())
}

fn migrate_schema(tx: &Transaction<'_>, scope: &WorkspaceScope) -> rusqlite::Result<()> {
    let application_id: i64 = tx.pragma_query_value(None, "application_id", |row| row.get(0))?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if (application_id, version) == (0, 0) {
        let objects: bool =
            tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |row| {
                row.get(0)
            })?;
        if objects {
            return Err(rusqlite::Error::InvalidQuery);
        }
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        tx.execute("INSERT INTO family_owner VALUES(1, ?1)", [&scope.id])?;
    } else {
        if application_id != APPLICATION_ID || !(1..=SCHEMA_VERSION).contains(&version) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        check_schema(tx, version)?;
    }
    check_owner(tx, scope)?;
    if version < 2 {
        tx.execute_batch(ARCHIVE_PERSONS)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    check_integrity(tx)
}

fn check_integrity(db: &Connection) -> rusqlite::Result<()> {
    let integrity: String = db.pragma_query_value(None, "quick_check", |row| row.get(0))?;
    let mut foreign_keys = db.prepare("PRAGMA foreign_key_check")?;
    if integrity != "ok" || foreign_keys.exists([])? {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(())
}

type SchemaEntry = (String, String, String, Option<String>);

fn schema(db: &Connection) -> rusqlite::Result<Vec<SchemaEntry>> {
    let mut statement =
        db.prepare("SELECT type,name,tbl_name,sql FROM main.sqlite_schema ORDER BY type,name")?;
    let rows = statement.query_map([], |row| {
        // SQLite preserves line endings from the build's schema.sql in the
        // stored DDL. Compare the exact schema apart from CRLF vs LF.
        let sql: Option<String> = row.get(3)?;
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            sql.map(|ddl| ddl.replace("\r\n", "\n")),
        ))
    })?;
    rows.collect()
}

fn check_schema(db: &Connection, version: i64) -> rusqlite::Result<()> {
    let expected = Connection::open_in_memory()?;
    expected.execute_batch(include_str!("schema.sql"))?;
    if version >= 2 {
        expected.execute_batch(ARCHIVE_PERSONS)?;
    }
    if schema(db)? != schema(&expected)? {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(())
}

fn check_owner(db: &Connection, scope: &WorkspaceScope) -> rusqlite::Result<()> {
    let owner: String = db.query_row(
        "SELECT workspace_id FROM main.family_owner WHERE singleton=1",
        [],
        |row| row.get(0),
    )?;
    if owner != scope.id {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(())
}

fn check_store(db: &Connection, scope: &WorkspaceScope) -> Result<(), String> {
    let (application, version, foreign_keys) = db
        .query_row(
            "SELECT (SELECT application_id FROM pragma_application_id),
                (SELECT user_version FROM pragma_user_version),
                (SELECT foreign_keys FROM pragma_foreign_keys)",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .map_err(|error| error.to_string())?;
    if (application, version, foreign_keys) != (APPLICATION_ID, SCHEMA_VERSION, 1) {
        return Err("Open a current Family Tree store with foreign keys enabled.".into());
    }
    check_schema(db, version)
        .and_then(|()| check_owner(db, scope))
        .map_err(|error| error.to_string())
}

fn create_dataset(
    db: &mut Connection,
    scope: &WorkspaceScope,
    name: &str,
) -> Result<String, String> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    check_store(&tx, scope)?;
    let id = tx
        .query_row(
            "INSERT INTO main.datasets(name) VALUES(?1) RETURNING id",
            [name.trim()],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    scope.publish(tx, id)
}

fn create_person(
    db: &mut Connection,
    scope: &WorkspaceScope,
    dataset_id: &str,
    name: &str,
) -> Result<String, String> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    check_store(&tx, scope)?;
    let id = tx
        .query_row(
            "INSERT INTO main.persons(dataset_id,display_name) VALUES(?1,?2) RETURNING id",
            rusqlite::params![dataset_id, name.trim()],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    scope.publish(tx, id)
}

mod snapshot;
mod store;

#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod tests;
