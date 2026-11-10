//! Explicit bounded read-only observations. Never a recovery/cleanup authority.
use super::*;
use crate::xmp_creation_intent::{CreationIntent, IntentEvidence};
const MAX_RECORDS: usize = 20;
const MAX_ROW: usize = 4096;
const READ_BUDGET: u64 = 1024 * 1024;

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Status {
    MatchesRecord,
    Different,
    Unavailable,
    RecordMismatch,
    NotChecked,
}
#[derive(Serialize, Debug)]
struct Entry {
    name: String,
    status: Status,
    bytes: Option<u64>,
    sha256: Option<String>,
    error: Option<String>,
    intent: IntentEvidence,
}
#[derive(Serialize, Debug)]
pub(crate) struct Inspection {
    id: i64,
    candidate_hash: String,
    entries: Vec<Entry>,
    limited: bool,
}
struct Creation {
    name: String,
    creator: String,
    parent: String,
    candidate: String,
    bytes: u64,
    intent_hash: String,
    intent: Option<CreationIntent>,
}
fn records(db: &Connection, workspace: &str, id: i64) -> Result<(Vec<Creation>, bool), String> {
    let size="length(CAST(name AS BLOB))+length(CAST(format_version AS BLOB))+length(CAST(creator_identity AS BLOB))+length(CAST(parent_identity AS BLOB))+length(CAST(candidate_hash AS BLOB))+length(CAST(candidate_bytes AS BLOB))+length(CAST(intent_hash AS BLOB))+coalesce(length(CAST(intent_state AS BLOB)),0)+coalesce(length(CAST(intent_backup_name AS BLOB)),0)+coalesce(length(CAST(intent_decision_hash AS BLOB)),0)";
    let fields = [
        "name",
        "format_version",
        "creator_identity",
        "parent_identity",
        "candidate_hash",
        "candidate_bytes",
        "intent_hash",
        "intent_state",
        "intent_backup_name",
        "intent_decision_hash",
    ]
    .iter()
    .map(|column| format!("CASE WHEN {size}<=?3 THEN {column} END"))
    .collect::<Vec<_>>()
    .join(",");
    let mut stmt=db.prepare(&format!("SELECT {size},{fields} FROM xmp_stage_creations WHERE workspace=?1 AND operation=?2 ORDER BY name LIMIT 21")).map_err(|_|"Creation records are unavailable or unsupported")?;
    let mut rows = stmt
        .query(params![workspace, id, MAX_ROW])
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut names = std::collections::HashSet::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        if out.len() == MAX_RECORDS {
            return Ok((out, true));
        }
        let size: usize = row.get(0).map_err(|_| "Invalid creation metadata size")?;
        if size > MAX_ROW {
            return Err("Creation metadata exceeds the inspection limit".into());
        }
        let name: String = row.get(1).map_err(|_| "Invalid creation name")?;
        let version: i64 = row.get(2).map_err(|_| "Invalid creation version")?;
        let creator: String = row.get(3).map_err(|_| "Invalid creator identity")?;
        let parent: String = row.get(4).map_err(|_| "Invalid creation parent")?;
        let candidate: String = row.get(5).map_err(|_| "Invalid creation candidate")?;
        let bytes: i64 = row.get(6).map_err(|_| "Invalid creation byte length")?;
        let intent: String = row.get(7).map_err(|_| "Invalid creation intent")?;
        let digest = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        if name.len() > 128
            || !crate::xmp_staging_inventory::matches_operation(&name, id)
            || !names.insert(name.clone())
            || !digest(&candidate)
            || !digest(&intent)
            || creator.len() > 256
            || creator.is_empty()
            || parent.len() > 256
            || parent.is_empty()
            || bytes < 0
            || bytes as u64 > crate::MAX_XMP_SIDECAR_BYTES
        {
            return Err(
                "Creation metadata is malformed, duplicated or unsupported; no files were read"
                    .into(),
            );
        }
        let history = crate::xmp_creation_intent::parse(
            version,
            id,
            &name,
            row.get(8).map_err(|_| "Invalid saved creation state")?,
            row.get(9).map_err(|_| "Invalid saved creation backup")?,
            row.get(10).map_err(|_| "Invalid saved creation decision")?,
        )?;
        out.push(Creation {
            name,
            creator,
            parent,
            candidate,
            bytes: bytes as u64,
            intent_hash: intent,
            intent: history,
        });
    }
    Ok((out, false))
}
#[cfg(windows)]
fn observe(
    guard: &Guard,
    workspace: &str,
    row: &Review,
    record: Creation,
    remaining: &mut u64,
) -> Entry {
    let mut entry = Entry {
        name: record.name.clone(),
        status: Status::Unavailable,
        bytes: None,
        sha256: None,
        error: None,
        intent: IntentEvidence::NotRecorded,
    };
    let result = (|| -> Result<(), String> {
        entry.intent = stage_records::historical_intent(
            workspace,
            row,
            record.intent.as_ref(),
            &record.intent_hash,
        )?;
        if entry.intent == IntentEvidence::Different {
            entry.status = Status::RecordMismatch;
            return Err("The saved creation intent conflicts with the retained journal; this file was not opened".into());
        }
        let parent = guard
            ._directories
            .last()
            .ok_or("Missing protected parent")?;
        if identity(parent)? != record.parent
            || record.candidate != row.candidate_hash
            || record.bytes != row.candidate.len() as u64
        {
            entry.status = Status::RecordMismatch;
            return Err(
                "Recorded bindings differ from this proposal or folder; the file was not read"
                    .into(),
            );
        }
        let mut file = relative_stage::inspect(parent, &record.name, row.id)?;
        if identity(&file)? != record.creator {
            return Err(
                "Current file identity differs from the creation record; contents were not read"
                    .into(),
            );
        }
        let length = file.metadata().map_err(|e| e.to_string())?.len();
        entry.bytes = Some(length);
        if length != record.bytes || length > crate::MAX_XMP_SIDECAR_BYTES {
            entry.status = Status::Different;
            return Err(
                "Current file length differs from the intended candidate; contents were not read"
                    .into(),
            );
        }
        if length + 1 > *remaining {
            entry.status = Status::NotChecked;
            return Err("The read budget was reached; this file's contents were not read".into());
        }
        *remaining -= length + 1;
        let mut bytes = Vec::new();
        (&mut file)
            .take(length + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        relative_stage::recheck(&file)?;
        if identity(&file)? != record.creator
            || file.metadata().map_err(|e| e.to_string())?.len() != length
        {
            return Err("File metadata changed during inspection; no match is reported".into());
        }
        entry.sha256 = Some(hash(&bytes));
        entry.status = if bytes == row.candidate.as_bytes() {
            Status::MatchesRecord
        } else {
            Status::Different
        };
        Ok(())
    })();
    if let Err(error) = result {
        entry.error = Some(error);
    }
    entry
}
#[cfg(not(windows))]
fn observe(_: &Guard, _: &str, _: &Review, record: Creation, _: &mut u64) -> Entry {
    let _ = (
        &record.creator,
        &record.parent,
        &record.candidate,
        record.bytes,
        &record.intent_hash,
        &record.intent,
    );
    Entry {
        name: record.name,
        status: Status::Unavailable,
        bytes: None,
        sha256: None,
        error: Some("Unsupported filesystem".into()),
        intent: IntentEvidence::NotRecorded,
    }
}
fn inspect_on(
    db: &mut Connection,
    workspace: &str,
    id: i64,
    candidate_hash: &str,
) -> Result<Inspection, String> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let row = load_review(&tx, workspace, id)?;
    if row.integrity_error.is_some() || row.candidate_hash != candidate_hash {
        return Err(
            "The saved proposal changed or failed integrity checks; refresh the review".into(),
        );
    }
    authorize(&tx, workspace, &row.root)?;
    let (records, mut limited) = records(&tx, workspace, id)?;
    let mut guard = Guard::open(&row.root, &row.path)?;
    bind_root(&tx, workspace, &row.root, &guard)?;
    if row.root_identity.as_deref() != Some(&guard.root_identity)
        || row.source_identity.as_deref() != Some(&guard.source_identity)
        || row.source_hash.as_deref() != Some(&guard.source_hash()?)
    {
        return Err("The original media or folder no longer matches this record; temporary files were not read".into());
    }
    let mut remaining = READ_BUDGET;
    let entries = records
        .into_iter()
        .map(|record| {
            let entry = observe(&guard, workspace, &row, record, &mut remaining);
            limited |= entry.status == Status::NotChecked;
            entry
        })
        .collect();
    // Drop, never commit: inspection does not persist even a new root binding.
    Ok(Inspection {
        id,
        candidate_hash: row.candidate_hash,
        entries,
        limited,
    })
}
#[tauri::command]
pub(crate) async fn xmp_review_stage_inspect(
    workspace: String,
    id: i64,
    candidate_hash: String,
) -> Result<Inspection, String> {
    xmp_task(move || {
        let mut db = crate::user_data::database()?;
        schema(&db)?;
        inspect_on(&mut db, &workspace, id, &candidate_hash)
    })
    .await
}

#[cfg(all(test, windows))]
mod tests {
    use super::super::step2_apply_tests::Fixture;
    use super::*;
    fn staged() -> (Fixture, Review, String) {
        let mut f = Fixture::new();
        let (row, view) = f.proposal();
        apply_on(
            &mut f.db,
            "w",
            row.id,
            &view.fingerprint,
            &row.candidate_hash,
            |point, _| {
                if point == "after_stage_flush" {
                    Err("fixture retained candidate".into())
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();
        let name =
            f.db.query_row("SELECT name FROM xmp_stage_creations", [], |r| r.get(0))
                .unwrap();
        (f, row, name)
    }
    fn inspect(f: &mut Fixture, row: &Review) -> Inspection {
        inspect_on(&mut f.db, "w", row.id, &row.candidate_hash).unwrap()
    }
    #[test]
    fn restart_inspection_matches_bytes_without_changing_files_or_decisions() {
        let (mut f, row, name) = staged();
        f.reopen();
        let original = fs::read(f.sidecar()).unwrap();
        let before = load_review(&f.db, "w", row.id).unwrap();
        let changes = f.db.total_changes();
        let report = inspect(&mut f, &row);
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].status, Status::MatchesRecord);
        assert_eq!(
            report.entries[0].sha256.as_deref(),
            Some(row.candidate_hash.as_str())
        );
        assert_eq!(report.entries[0].bytes, Some(row.candidate.len() as u64));
        assert!(!report.limited);
        assert_eq!(
            fs::read(f.root.join(name)).unwrap(),
            row.candidate.as_bytes()
        );
        assert_eq!(fs::read(f.sidecar()).unwrap(), original);
        assert_eq!(load_review(&f.db, "w", row.id).unwrap(), before);
        assert_eq!(f.db.total_changes(), changes);
    }
    #[test]
    fn same_length_edits_and_length_changes_are_not_matches() {
        for same_length in [false, true] {
            let (mut f, row, name) = staged();
            let changed = if same_length {
                vec![b'x'; row.candidate.len()]
            } else {
                b"short".to_vec()
            };
            fs::write(f.root.join(&name), &changed).unwrap();
            let report = inspect(&mut f, &row);
            assert_eq!(report.entries[0].status, Status::Different);
            assert_eq!(report.entries[0].sha256.is_some(), same_length);
            assert_eq!(fs::read(f.root.join(name)).unwrap(), changed);
        }
    }
    #[test]
    fn replacement_and_aliases_are_refused_before_content_reads() {
        for alias in [false, true] {
            let (mut f, row, name) = staged();
            let path = f.root.join(name);
            let retained = f.root.join("retained-stage.tmp");
            if alias {
                fs::hard_link(&path, &retained).unwrap();
            } else {
                fs::rename(&path, &retained).unwrap();
                fs::write(&path, row.candidate.as_bytes()).unwrap();
            }
            let report = inspect(&mut f, &row);
            assert_eq!(report.entries[0].status, Status::Unavailable);
            assert!(report.entries[0].sha256.is_none());
            assert_eq!(fs::read(path).unwrap(), row.candidate.as_bytes());
            assert_eq!(fs::read(retained).unwrap(), row.candidate.as_bytes());
        }
    }
    #[test]
    fn active_writers_cause_refusal_without_a_weaker_fallback() {
        use std::os::windows::fs::OpenOptionsExt;
        let (mut f, row, name) = staged();
        let writer = fs::OpenOptions::new()
            .write(true)
            .share_mode(7)
            .open(f.root.join(name))
            .unwrap();
        let report = inspect(&mut f, &row);
        assert_eq!(report.entries[0].status, Status::Unavailable);
        assert!(report.entries[0].sha256.is_none());
        drop(writer);
        assert_eq!(
            inspect(&mut f, &row).entries[0].status,
            Status::MatchesRecord
        );
    }
    #[test]
    fn record_parent_candidate_and_length_must_match_before_opening() {
        for sql in [
            "UPDATE xmp_stage_creations SET parent_identity='1:2:3'",
            "UPDATE xmp_stage_creations SET candidate_hash=replace(candidate_hash,'a','b')||'0'",
            "UPDATE xmp_stage_creations SET candidate_bytes=candidate_bytes+1",
        ] {
            let (mut f, row, _) = staged();
            if sql.contains("candidate_hash") {
                f.db.execute(
                    "UPDATE xmp_stage_creations SET candidate_hash=?1",
                    ["0".repeat(64)],
                )
                .unwrap();
            } else {
                f.db.execute_batch(sql).unwrap();
            }
            let report = inspect(&mut f, &row);
            assert_eq!(report.entries[0].status, Status::RecordMismatch);
            assert!(report.entries[0].bytes.is_none() && report.entries[0].sha256.is_none());
        }
    }
    #[test]
    fn stale_source_authorization_and_proposals_block_all_stage_reads() {
        for mode in 0..5 {
            let (mut f, row, _) = staged();
            match mode {
                0 => {
                    fs::write(&f.source, b"changed media").unwrap();
                }
                1 => {
                    f.db.execute("UPDATE user_data SET value='[]'", []).unwrap();
                }
                2 => {
                    f.db.execute("UPDATE xmp_folder_bindings SET identity='changed'", [])
                        .unwrap();
                }
                3 => {
                    f.db.execute("UPDATE xmp_operations SET candidate='corrupt'", [])
                        .unwrap();
                }
                _ => (),
            }
            let expected = if mode == 4 {
                "stale"
            } else {
                &row.candidate_hash
            };
            assert!(inspect_on(&mut f.db, "w", row.id, expected).is_err());
            if mode == 0 {
                fs::write(&f.source, b"original-media").unwrap();
            }
        }
    }
    #[test]
    fn missing_or_directory_stages_are_never_created_or_followed() {
        for directory in [false, true] {
            let (mut f, row, name) = staged();
            let path = f.root.join(name);
            fs::remove_file(&path).unwrap();
            if directory {
                fs::create_dir(&path).unwrap();
            }
            let report = inspect(&mut f, &row);
            assert_eq!(report.entries[0].status, Status::Unavailable);
            assert_eq!(path.exists(), directory);
            assert!(report.entries[0].sha256.is_none());
        }
    }
    #[test]
    fn malformed_metadata_fails_before_any_stage_observation() {
        for sql in [
            "UPDATE xmp_stage_creations SET name='../foreign.tmp'",
            "UPDATE xmp_stage_creations SET format_version=3",
            "UPDATE xmp_stage_creations SET intent_hash='bad'",
            "UPDATE xmp_stage_creations SET name=zeroblob(2000000)",
            "UPDATE xmp_stage_creations SET candidate_bytes=-1",
        ] {
            let (mut f, row, _) = staged();
            f.db.execute_batch(sql).unwrap();
            assert!(
                inspect_on(&mut f.db, "w", row.id, &row.candidate_hash).is_err(),
                "{sql}"
            );
        }
    }
    #[test]
    fn record_count_is_bounded_and_other_owners_are_not_inspected() {
        let (mut f, row, name) = staged();
        for stamp in 1..=22 {
            f.db.execute("INSERT INTO xmp_stage_creations SELECT workspace,operation,?1,format_version,creator_identity,parent_identity,candidate_hash,candidate_bytes,intent_hash,intent_state,intent_backup_name,intent_decision_hash FROM xmp_stage_creations WHERE name=?2",params![format!(".openphoto-xmp-{}-{}-{stamp}.tmp",std::process::id(),row.id),name]).unwrap();
        }
        let report = inspect(&mut f, &row);
        assert_eq!(report.entries.len(), 20);
        assert!(report.limited);
        f.db.execute("UPDATE xmp_stage_creations SET workspace='other'", [])
            .unwrap();
        assert!(inspect(&mut f, &row).entries.is_empty());
    }
    #[test]
    fn cumulative_content_budget_leaves_remaining_files_unread() {
        let (mut f, mut row, name) = staged();
        row.candidate = "x".repeat(crate::MAX_XMP_SIDECAR_BYTES as usize);
        row.candidate_hash = hash(row.candidate.as_bytes());
        f.db.execute(
            "UPDATE xmp_operations SET candidate=?1,candidate_hash=?2",
            params![row.candidate, row.candidate_hash],
        )
        .unwrap();
        f.db.execute("DELETE FROM xmp_stage_creations", []).unwrap();
        fs::remove_file(f.root.join(name)).unwrap();
        let guard = Guard::open(f.root.to_str().unwrap(), f.source.to_str().unwrap()).unwrap();
        let parent = identity(guard._directories.last().unwrap()).unwrap();
        drop(guard);
        for stamp in 1..=5 {
            let name = format!(".openphoto-xmp-123-{}-{stamp}.tmp", row.id);
            let path = f.root.join(&name);
            fs::write(&path, row.candidate.as_bytes()).unwrap();
            let creator = identity(&fs::File::open(&path).unwrap()).unwrap();
            f.db.execute(
                "INSERT INTO xmp_stage_creations(workspace,operation,name,format_version,creator_identity,parent_identity,candidate_hash,candidate_bytes,intent_hash) VALUES('w',?1,?2,1,?3,?4,?5,?6,?7)",
                params![
                    row.id,
                    name,
                    creator,
                    parent,
                    row.candidate_hash,
                    row.candidate.len() as i64,
                    "a".repeat(64)
                ],
            )
            .unwrap();
        }
        let report = inspect(&mut f, &row);
        assert!(report.limited);
        assert_eq!(
            report
                .entries
                .iter()
                .filter(|e| e.status == Status::MatchesRecord)
                .count(),
            3
        );
        assert_eq!(
            report
                .entries
                .iter()
                .filter(|e| e.status == Status::NotChecked && e.sha256.is_none())
                .count(),
            2
        );
    }
    #[test]
    fn captured_intent_survives_handled_refusal_and_later_cancellation() {
        let (mut f, row, _) = staged();
        let saved = load_review(&f.db, "w", row.id).unwrap();
        assert_eq!(saved.state, "review_required");
        assert!(saved.decision_hash.is_none() && saved.backup_name.is_none());
        assert_eq!(
            inspect(&mut f, &row).entries[0].intent,
            IntentEvidence::Consistent
        );
        review_decide_on(&mut f.db, "w", row.id, "cancelled", &row.candidate_hash).unwrap();
        f.reopen();
        let report = inspect(&mut f, &row);
        assert_eq!(report.entries[0].intent, IntentEvidence::Consistent);
        assert_eq!(report.entries[0].status, Status::MatchesRecord);
        assert_eq!(load_review(&f.db, "w", row.id).unwrap().state, "cancelled");
    }
    #[test]
    fn automatic_and_applied_intents_remain_checkable_after_publication() {
        for existing in [false, true] {
            let mut f = Fixture::new();
            if existing {
                let (row, view) = f.proposal();
                f.apply(&row, &view).unwrap();
            } else {
                fs::remove_file(f.sidecar()).unwrap();
                let result = batch(
                    &mut f.db,
                    "w".into(),
                    f.root.to_str().unwrap().into(),
                    vec![f.source.to_str().unwrap().into()],
                    vec!["New".into()],
                )
                .unwrap();
                assert!(result.errors.is_empty());
            }
            f.reopen();
            let row = list_history(&f.db, "w", true).unwrap().remove(0);
            let report = inspect(&mut f, &row);
            assert_eq!(report.entries[0].intent, IntentEvidence::Consistent);
            assert_eq!(report.entries[0].status, Status::Unavailable); // published stage name is gone
        }
    }
    #[test]
    fn explicit_restore_does_not_erase_the_original_creation_intent() {
        let mut f = Fixture::new();
        let (row, view) = f.proposal();
        apply_on(
            &mut f.db,
            "w",
            row.id,
            &view.fingerprint,
            &row.candidate_hash,
            |point, path| {
                if point == "after_original_move" {
                    fs::write(path, b"competing destination").unwrap();
                    return Err("fixture interruption".into());
                }
                Ok(())
            },
        )
        .unwrap_err();
        fs::remove_file(f.sidecar()).unwrap();
        let ready = review_snapshot_on(&mut f.db, "w", row.id).unwrap();
        assert!(ready.can_restore);
        restore_on(
            &mut f.db,
            "w",
            row.id,
            &ready.fingerprint,
            &row.candidate_hash,
            |_, _| Ok(()),
        )
        .unwrap();
        f.reopen();
        let report = inspect(&mut f, &row);
        assert_eq!(report.entries[0].intent, IntentEvidence::Consistent);
        assert_eq!(report.entries[0].status, Status::Different); // empty stage before candidate write
        assert_eq!(load_review(&f.db, "w", row.id).unwrap().state, "restored");
    }
    #[test]
    fn valid_looking_conflicting_digests_block_stage_opens() {
        let (mut f, row, name) = staged();
        let original = fs::read(f.sidecar()).unwrap();
        f.db.execute(
            "UPDATE xmp_stage_creations SET intent_hash=?1",
            ["0".repeat(64)],
        )
        .unwrap();
        let report = inspect(&mut f, &row);
        assert_eq!(report.entries[0].intent, IntentEvidence::Different);
        assert_eq!(report.entries[0].status, Status::RecordMismatch);
        assert!(report.entries[0].bytes.is_none() && report.entries[0].sha256.is_none());
        assert_eq!(
            fs::read(f.root.join(name)).unwrap(),
            row.candidate.as_bytes()
        );
        assert_eq!(fs::read(f.sidecar()).unwrap(), original);
    }
    #[test]
    fn legacy_migration_keeps_unknown_intent_without_backfilling_history() {
        let (mut f, row, name) = staged();
        f.db.execute_batch("UPDATE xmp_stage_creations SET format_version=1,intent_state=NULL,intent_backup_name=NULL,intent_decision_hash=NULL;
            ALTER TABLE xmp_stage_creations DROP COLUMN intent_state;
            ALTER TABLE xmp_stage_creations DROP COLUMN intent_backup_name;
            ALTER TABLE xmp_stage_creations DROP COLUMN intent_decision_hash;").unwrap();
        let digest: String =
            f.db.query_row("SELECT intent_hash FROM xmp_stage_creations", [], |r| {
                r.get(0)
            })
            .unwrap();
        schema(&f.db).unwrap();
        schema(&f.db).unwrap();
        let saved:(String,Option<String>,Option<String>,Option<String>)=f.db.query_row("SELECT intent_hash,intent_state,intent_backup_name,intent_decision_hash FROM xmp_stage_creations",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).unwrap();
        assert_eq!(saved, (digest, None, None, None));
        let report = inspect(&mut f, &row);
        assert_eq!(report.entries[0].intent, IntentEvidence::NotRecorded);
        assert_eq!(report.entries[0].status, Status::MatchesRecord);
        assert_eq!(
            fs::read(f.root.join(name)).unwrap(),
            row.candidate.as_bytes()
        );
    }
}
