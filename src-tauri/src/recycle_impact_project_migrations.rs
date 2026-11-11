//! Private migration bookkeeping only. Never migrate drafts or infer media paths from IDs.
use super::*;

// Three 120-byte opaque identities plus the longest supported kind, "sequence".
const MAX_MIGRATION_ROW: usize = 368;
impl Scan<'_> {
    pub(super) fn project_migrations(&mut self, db: &Connection) -> Result<(), String> {
        self.record(b"project migration inventory v1")?;
        if !self.table_present(db, "workspace_video_migrations")? {
            return Ok(());
        }
        self.note("Saved project migration mappings were fingerprinted privately; mappings do not establish media paths, source/range ownership or selected-file usage");
        self.note("Migration source/target availability and historical continuity remain unchecked; retained mappings do not prove that legacy drafts or copied projects still exist");
        // Fixed SQL identifiers only; gate extraction before allocating any saved strings.
        let size = "length(CAST(workspace AS BLOB))+length(CAST(kind AS BLOB))+length(CAST(legacy_id AS BLOB))+length(CAST(project_id AS BLOB))";
        let bounded = |column: &str| format!("CASE WHEN {size}<=?1 THEN {column} END");
        let sql = format!("SELECT {size},{},{},{},{} FROM workspace_video_migrations ORDER BY workspace,kind,legacy_id LIMIT 1001",bounded("workspace"),bounded("kind"),bounded("legacy_id"),bounded("project_id"));
        let mut statement = db
            .prepare(&sql)
            .map_err(|_| "Project migration schema is unsupported")?;
        let mut rows = statement
            .query([MAX_MIGRATION_ROW])
            .map_err(|_| "Project migration snapshot is unavailable")?;
        let mut identities = HashSet::new();
        while let Some(row) = rows
            .next()
            .map_err(|_| "Project migration row is unavailable")?
        {
            self.entry()?;
            let size: usize = row
                .get(0)
                .map_err(|_| "Invalid project migration row size")?;
            if size > MAX_MIGRATION_ROW || size > self.remaining {
                return Err("Project migration metadata exceeds the review byte budget".into());
            }
            let workspace: String = row
                .get(1)
                .map_err(|_| "Invalid project migration workspace")?;
            let kind: String = row.get(2).map_err(|_| "Invalid project migration kind")?;
            let legacy_id: String = row
                .get(3)
                .map_err(|_| "Invalid legacy migration identity")?;
            let project_id: String = row
                .get(4)
                .map_err(|_| "Invalid migrated project identity")?;
            for id in [&workspace, &legacy_id, &project_id] {
                label(id, 120)?;
            }
            if !matches!(kind.as_str(), "single" | "sequence") {
                return Err(
                    "Unsupported project migration kind; preserve the record for review".into(),
                );
            }
            if !identities.insert((workspace.clone(), kind.clone(), legacy_id.clone())) {
                return Err(
                    "Ambiguous project migration identity; preserve the records for review".into(),
                );
            }
            self.record(
                &serde_json::to_vec(&(&workspace, &kind, &legacy_id, &project_id))
                    .map_err(|_| "Project migration metadata cannot be fingerprinted")?,
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "recycle_impact_project_migration_tests.rs"]
mod tests;
