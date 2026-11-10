//! Durable creation observations, never restart ownership or cleanup permission.
use super::*;
use crate::xmp_creation_intent::{CreationIntent, IntentEvidence};

pub(super) struct Stage {
    #[cfg(windows)]
    pub(super) file: fs::File,
    pub(super) name: String,
    creator_identity: String,
    parent_identity: String,
    candidate_hash: String,
    candidate_bytes: i64,
    intent_hash: String,
    intent: CreationIntent,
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
pub(super) fn historical_intent(
    workspace: &str,
    row: &Review,
    intent: Option<&CreationIntent>,
    digest: &str,
) -> Result<IntentEvidence, String> {
    let Some(intent) = intent else {
        return Ok(IntentEvidence::NotRecorded);
    };
    let mut creation = row.clone();
    creation.state = intent.state.clone();
    creation.backup_name = intent.backup_name.clone();
    creation.decision_hash = intent.decision_hash.clone();
    let coherent = if creation.original.is_some() {
        creation.state == "applying" && creation.backup_name.is_some()
    } else {
        creation.backup_name.is_none()
    };
    Ok(
        if coherent && intent_hash(workspace, &creation)? == digest {
            IntentEvidence::Consistent
        } else {
            IntentEvidence::Different
        },
    )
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
    let intent = crate::xmp_creation_intent::parse(
        2,
        row.id,
        &name,
        Some(row.state.clone()),
        row.backup_name.clone(),
        row.decision_hash.clone(),
    )?
    .ok_or("Missing creation intent")?;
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
        intent,
        file,
        name,
    };
    // The caller commits while retaining this exclusive creator handle, before
    // writing candidate bytes or moving the original. Never replace an attempt.
    db.execute(
        "INSERT INTO xmp_stage_creations(workspace,operation,name,format_version,creator_identity,parent_identity,candidate_hash,candidate_bytes,intent_hash,intent_state,intent_backup_name,intent_decision_hash) VALUES(?1,?2,?3,2,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![workspace,row.id,stage.name,stage.creator_identity,stage.parent_identity,stage.candidate_hash,stage.candidate_bytes,stage.intent_hash,stage.intent.state,stage.intent.backup_name,stage.intent.decision_hash],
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
        "SELECT EXISTS(SELECT 1 FROM xmp_stage_creations WHERE workspace=?1 AND operation=?2 AND name=?3 AND format_version=2 AND creator_identity=?4 AND parent_identity=?5 AND candidate_hash=?6 AND candidate_bytes=?7 AND intent_hash=?8 AND intent_state=?9 AND intent_backup_name IS ?10 AND intent_decision_hash IS ?11)",
        params![workspace,row.id,stage.name,stage.creator_identity,stage.parent_identity,stage.candidate_hash,stage.candidate_bytes,stage.intent_hash,stage.intent.state,stage.intent.backup_name,stage.intent.decision_hash],
        |r|r.get(0),
    ).map_err(|e|e.to_string())?;
    if !matches {
        return Err("Staging creation record changed; all versions have been preserved".into());
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::super::step2_apply_tests::Fixture;
    use super::*;
    #[test]
    fn every_retained_binding_participates_in_historical_consistency() {
        let mut f = Fixture::new();
        let (mut row, view) = f.proposal();
        row.state = "applying".into();
        row.backup_name = Some(format!(
            ".openphoto-xmp-original-{}-{}.bak",
            row.id,
            std::process::id()
        ));
        row.decision_hash = Some(view.fingerprint);
        let intent = CreationIntent {
            state: row.state.clone(),
            backup_name: row.backup_name.clone(),
            decision_hash: row.decision_hash.clone(),
        };
        let digest = intent_hash("w", &row).unwrap();
        let mut later = row.clone();
        later.state = "restored".into();
        later.decision_hash = Some("later decision".into());
        later.backup_name = None;
        assert_eq!(
            historical_intent("w", &later, Some(&intent), &digest).unwrap(),
            IntentEvidence::Consistent
        );
        assert_eq!(
            historical_intent("w", &later, None, &digest).unwrap(),
            IntentEvidence::NotRecorded
        );
        assert_eq!(
            historical_intent("other", &later, Some(&intent), &digest).unwrap(),
            IntentEvidence::Different
        );
        for field in 0..11 {
            let mut changed = later.clone();
            match field {
                0 => changed.id += 1,
                1 => changed.path.push_str("changed"),
                2 => changed.root.push_str("changed"),
                3 => changed.original = Some("changed".into()),
                4 => changed.original_hash = Some("changed".into()),
                5 => changed.candidate.push_str("changed"),
                6 => changed.candidate_hash.push_str("changed"),
                7 => changed.identity = Some("changed".into()),
                8 => changed.source_identity = Some("changed".into()),
                9 => changed.root_identity = Some("changed".into()),
                _ => changed.source_hash = Some("changed".into()),
            }
            assert_eq!(
                historical_intent("w", &changed, Some(&intent), &digest).unwrap(),
                IntentEvidence::Different,
                "field {field}"
            );
        }
    }
    #[test]
    fn original_intent_fields_are_committed_before_writes_or_original_moves() {
        let mut f = Fixture::new();
        let (row, view) = f.proposal();
        let database = f.root.join("user-data.sqlite");
        let expected = view.fingerprint.clone();
        apply_on(&mut f.db,"w",row.id,&view.fingerprint,&row.candidate_hash,|point,path| {
            if point=="after_stage_binding_commit" {
                let db=Connection::open(&database).unwrap();
                let (version,state,backup,decision):(i64,String,String,String)=db.query_row("SELECT format_version,intent_state,intent_backup_name,intent_decision_hash FROM xmp_stage_creations",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).unwrap();
                assert_eq!(version,2);assert_eq!(state,"applying");assert_eq!(decision,expected);
                assert!(backup.starts_with(&format!(".openphoto-xmp-original-{}-",row.id)));
                assert_eq!(fs::read(path).unwrap(),row.original.as_ref().unwrap().as_bytes());
                let stage:String=db.query_row("SELECT name FROM xmp_stage_creations",[],|r|r.get(0)).unwrap();
                assert_eq!(fs::metadata(path.with_file_name(stage)).unwrap().len(),0);
                return Err("fixture stopped after durable intent".into());
            }
            Ok(())
        }).unwrap_err();
        f.reopen();
        let count:i64=f.db.query_row("SELECT count(*) FROM xmp_stage_creations WHERE format_version=2 AND intent_state='applying'",[],|r|r.get(0)).unwrap();
        assert_eq!(count, 1);
    }
}
