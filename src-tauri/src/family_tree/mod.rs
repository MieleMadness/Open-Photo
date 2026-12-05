//! Native genealogy storage. The module is test-gated while recovery and installed
//! workspace isolation are evaluated. Its schema has no health or AI fields.
use crate::user_data::{setting_from, workspace_roots_from};
use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::time::Duration;

const APPLICATION_ID: i64 = 0x4f504654; // OPFT
const SCHEMA_VERSION: i64 = 2;

struct WorkspaceScope {
    id: String,
    generation: u64,
}

impl WorkspaceScope {
    fn active(settings: &Connection) -> Result<String, String> {
        let id = setting_from(settings, "openphoto.activeWorkspace")?
            .filter(|id| !id.is_empty())
            .ok_or("Choose a saved workspace before opening Family Tree")?;
        workspace_roots_from(settings, &id)?;
        Ok(id)
    }

    fn admit(settings: &Connection) -> Result<Self, String> {
        let policy = crate::ai_index::manual_policy_guard()?;
        Ok(Self {
            id: Self::active(settings)?,
            generation: *policy,
        })
    }

    fn publish<T>(
        &self,
        settings: &Connection,
        tx: Transaction<'_>,
        value: T,
    ) -> Result<T, String> {
        let policy = crate::ai_index::manual_policy_guard()?;
        if *policy != self.generation || Self::active(settings)? != self.id {
            return Err("The active workspace changed. Reopen Family Tree.".into());
        }
        tx.commit().map_err(|error| error.to_string())?;
        Ok(value)
    }
}

fn migrate(db: &mut Connection, settings: &Connection) -> Result<(), String> {
    let scope = WorkspaceScope::admit(settings)?;
    db.busy_timeout(Duration::from_secs(5))
        .map_err(|error| error.to_string())?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")
        .map_err(|error| error.to_string())?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    migrate_schema(&tx, &scope).map_err(|error| error.to_string())?;
    scope.publish(settings, tx, ())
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
    } else if application_id != APPLICATION_ID || !(1..=SCHEMA_VERSION).contains(&version) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    check_owner(tx, scope)?;
    if version < 2 {
        tx.execute_batch("ALTER TABLE persons ADD COLUMN archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1));")?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    let integrity: String = tx.pragma_query_value(None, "quick_check", |row| row.get(0))?;
    let mut foreign_keys = tx.prepare("PRAGMA foreign_key_check")?;
    if integrity != "ok" || foreign_keys.exists([])? {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(())
}

fn check_owner(db: &Connection, scope: &WorkspaceScope) -> rusqlite::Result<()> {
    let owner: String = db.query_row(
        "SELECT workspace_id FROM family_owner WHERE singleton=1",
        [],
        |row| row.get(0),
    )?;
    if owner != scope.id {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(())
}

fn create_dataset(
    db: &mut Connection,
    settings: &Connection,
    name: &str,
) -> Result<String, String> {
    let scope = WorkspaceScope::admit(settings)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    check_owner(&tx, &scope).map_err(|error| error.to_string())?;
    let id = tx
        .query_row(
            "INSERT INTO datasets(name) VALUES(?1) RETURNING id",
            [name.trim()],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    scope.publish(settings, tx, id)
}

fn create_person(
    db: &mut Connection,
    settings: &Connection,
    dataset_id: &str,
    name: &str,
) -> Result<String, String> {
    let scope = WorkspaceScope::admit(settings)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    check_owner(&tx, &scope).map_err(|error| error.to_string())?;
    let id = tx
        .query_row(
            "INSERT INTO persons(dataset_id,display_name) VALUES(?1,?2) RETURNING id",
            rusqlite::params![dataset_id, name.trim()],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    scope.publish(settings, tx, id)
}

#[cfg(test)]
mod tests;
