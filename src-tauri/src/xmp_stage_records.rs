//! Durable creation observations, never restart ownership or cleanup permission.
use super::*;

pub(super) struct Stage {
    #[cfg(windows)]
    pub(super) file: fs::File,
    pub(super) name: String,
    creator_identity: String,
    parent_identity: String,
    candidate_hash: String,
    candidate_bytes: i64,
    intent_hash: String,
}

fn intent_hash(workspace: &str, row: &Review) -> Result<String, String> {
    // Review skips these internal fields in its wire contract. Bind them here
    // explicitly, along with every stored review field and the workspace.
    Ok(hash(
        serde_json::to_vec(&(1u8, workspace, row, &row.root, &row.decision_hash))
            .map_err(|e| e.to_string())?
            .as_slice(),
    ))
}

#[cfg(windows)]
pub(super) fn create(
    db: &Connection,
    workspace: &str,
    row: &Review,
    guard: &Guard,
) -> Result<Stage, String> {
    if db.is_autocommit() {
        return Err("Staging creation requires a protected journal transaction".into());
    }
    if row.integrity_error.is_some()
        || !matches!(row.state.as_str(), "prepared" | "applying")
        || row.candidate.len() as u64 > crate::MAX_XMP_SIDECAR_BYTES
    {
        return Err("Invalid staging intent; no temporary file was created".into());
    }
    let parent = guard
        ._directories
        .last()
        .ok_or("Missing pinned staging parent")?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let name = format!(
        ".openphoto-xmp-{}-{}-{stamp}.tmp",
        std::process::id(),
        row.id
    );
    let file = relative_stage::create(parent, &name, row.id)?;
    let stage = Stage {
        creator_identity: identity(&file)?,
        parent_identity: identity(parent)?,
        candidate_hash: row.candidate_hash.clone(),
        candidate_bytes: row
            .candidate
            .len()
            .try_into()
            .map_err(|_| "Candidate is too large")?,
        intent_hash: intent_hash(workspace, row)?,
        file,
        name,
    };
    // The caller commits while retaining this exclusive creator handle, before
    // writing candidate bytes or moving the original. Never replace an attempt.
    db.execute(
        "INSERT INTO xmp_stage_creations(workspace,operation,name,format_version,creator_identity,parent_identity,candidate_hash,candidate_bytes,intent_hash) VALUES(?1,?2,?3,1,?4,?5,?6,?7,?8)",
        params![workspace,row.id,stage.name,stage.creator_identity,stage.parent_identity,stage.candidate_hash,stage.candidate_bytes,stage.intent_hash],
    ).map_err(|e|format!("Staging creation could not be journaled; empty stage retained: {e}"))?;
    Ok(stage)
}

#[cfg(not(windows))]
pub(super) fn create(_: &Connection, _: &str, _: &Review, _: &Guard) -> Result<Stage, String> {
    Err("Unsupported filesystem".into())
}

pub(super) fn verify(
    db: &Connection,
    workspace: &str,
    row: &Review,
    stage: &Stage,
) -> Result<(), String> {
    if db.is_autocommit() || intent_hash(workspace, row)? != stage.intent_hash {
        return Err("Staging intent changed; all versions have been preserved".into());
    }
    // Compare bounded expected values in SQLite, without loading possibly
    // damaged journal strings. A changed/deleted record cannot authorize I/O.
    let matches: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM xmp_stage_creations WHERE workspace=?1 AND operation=?2 AND name=?3 AND format_version=1 AND creator_identity=?4 AND parent_identity=?5 AND candidate_hash=?6 AND candidate_bytes=?7 AND intent_hash=?8)",
        params![workspace,row.id,stage.name,stage.creator_identity,stage.parent_identity,stage.candidate_hash,stage.candidate_bytes,stage.intent_hash],
        |r|r.get(0),
    ).map_err(|e|e.to_string())?;
    if !matches {
        return Err("Staging creation record changed; all versions have been preserved".into());
    }
    Ok(())
}
