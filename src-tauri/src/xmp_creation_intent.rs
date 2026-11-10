//! Saved intent metadata and syntax only; no physical ownership inference.
use serde::Serialize;
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct CreationIntent {
    pub(crate) state: String,
    pub(crate) backup_name: Option<String>,
    pub(crate) decision_hash: Option<String>,
}
#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum IntentEvidence {
    Consistent,
    Different,
    NotRecorded,
}
pub(crate) fn parse(
    version: i64,
    operation: i64,
    name: &str,
    state: Option<String>,
    backup_name: Option<String>,
    decision_hash: Option<String>,
) -> Result<Option<CreationIntent>, String> {
    if operation <= 0
        || operation > 9_007_199_254_740_991
        || name.len() > 128
        || !crate::xmp_staging_inventory::matches_operation(name, operation)
    {
        return Err("Invalid creation operation or filename".into());
    }
    if version == 1 && state.is_none() && backup_name.is_none() && decision_hash.is_none() {
        return Ok(None);
    }
    if version != 2 {
        return Err("Unsupported or inconsistent creation-intent version".into());
    }
    let state = state.ok_or("Saved creation intent is missing")?;
    let valid = match state.as_str() {
        "prepared" => backup_name.is_none() && decision_hash.is_none(),
        "applying" => decision_hash
            .as_ref()
            .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())),
        _ => false,
    };
    if !valid {
        return Err("Saved creation intent is malformed".into());
    }
    if let Some(backup) = &backup_name {
        let pid = name
            .split('-')
            .nth(2)
            .ok_or("Missing creation process identity")?;
        if backup != &format!(".openphoto-xmp-original-{operation}-{pid}.bak") {
            return Err("Saved creation backup name does not match this attempt".into());
        }
    }
    Ok(Some(CreationIntent {
        state,
        backup_name,
        decision_hash,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const NAME: &str = ".openphoto-xmp-123-7-456.tmp";
    #[test]
    fn legacy_metadata_stays_unknown_without_invented_fields() {
        assert_eq!(parse(1, 7, NAME, None, None, None).unwrap(), None);
        assert!(parse(1, 7, NAME, Some("prepared".into()), None, None).is_err());
    }
    #[test]
    fn prepared_and_reviewed_intents_preserve_optional_backup_semantics() {
        let automatic = parse(2, 7, NAME, Some("prepared".into()), None, None)
            .unwrap()
            .unwrap();
        assert_eq!(automatic.state, "prepared");
        for backup in [None, Some(".openphoto-xmp-original-7-123.bak".into())] {
            let reviewed = parse(
                2,
                7,
                NAME,
                Some("applying".into()),
                backup.clone(),
                Some("a".repeat(64)),
            )
            .unwrap()
            .unwrap();
            assert_eq!(reviewed.backup_name, backup);
        }
    }
    #[test]
    fn unsafe_or_future_intent_fields_fail_closed() {
        for (version, state, backup, decision) in [
            (3, None, None, None),
            (2, None, None, None),
            (2, Some("applied"), None, None),
            (2, Some("prepared"), None, Some("a".repeat(64))),
            (2, Some("applying"), None, None),
            (2, Some("applying"), None, Some("invalid".into())),
            (
                2,
                Some("applying"),
                Some("../foreign.bak"),
                Some("a".repeat(64)),
            ),
            (
                2,
                Some("applying"),
                Some(".openphoto-xmp-original-8-123.bak"),
                Some("a".repeat(64)),
            ),
            (
                2,
                Some("applying"),
                Some(".openphoto-xmp-original-7-124.bak"),
                Some("a".repeat(64)),
            ),
        ] {
            assert!(parse(
                version,
                7,
                NAME,
                state.map(str::to_string),
                backup.map(str::to_string),
                decision
            )
            .is_err());
        }
        assert!(parse(2, 7, "../foreign.tmp", Some("prepared".into()), None, None).is_err());
        assert!(parse(
            2,
            9_007_199_254_740_992,
            NAME,
            Some("prepared".into()),
            None,
            None
        )
        .is_err());
    }
}
