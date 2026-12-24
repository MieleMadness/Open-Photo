//! Library-wide saved annotations, never source access or removal authority.
use super::*;
use serde::de::{MapAccess, Visitor};
use std::{fmt, marker::PhantomData};
const MAX_PATHS: usize = 50_000;

struct UniqueMap<T>(BTreeMap<String, T>);
impl<'de, T: Deserialize<'de>> Deserialize<'de> for UniqueMap<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Unique<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Unique<T> {
            type Value = UniqueMap<T>;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("unique bounded annotation keys")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut values = BTreeMap::new();
                while let Some((key, value)) = map.next_entry::<String, T>()? {
                    if values.len() >= MAX_PATHS || values.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom(
                            "Duplicate or excessive annotation keys",
                        ));
                    }
                }
                Ok(UniqueMap(values))
            }
        }
        deserializer.deserialize_map(Unique(PhantomData))
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<T> {
    #[serde(rename = "schemaVersion")]
    version: u64,
    value: UniqueMap<T>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Saved<T> {
    Bare(UniqueMap<T>),
    Versioned(Envelope<T>),
}
fn decode<T: serde::de::DeserializeOwned>(raw: &str) -> Result<BTreeMap<String, T>, String> {
    match serde_json::from_str::<Saved<T>>(raw)
        .map_err(|_| "Saved annotations are malformed, duplicated or too large")?
    {
        Saved::Bare(values) => Ok(values.0),
        Saved::Versioned(envelope) if envelope.version == 1 => Ok(envelope.value.0),
        _ => Err("Unsupported saved annotation version".into()),
    }
}
impl Scan<'_> {
    pub(super) fn people_names_value(&mut self, raw: &str) -> Result<(), String> {
        // Preserve the renderer's reserved envelope/version semantics, then reject duplicate keys.
        decode_setting(raw)?;
        let names = decode::<String>(raw)?;
        self.note("Legacy People name preferences and retained settings history are fingerprinted privately; their opaque IDs are not mapped to current people, paths, workspaces or media ownership");
        for (id, name) in names {
            self.entry()?;
            if id.len() > 1024 || name.len() > 4096 {
                return Err("Legacy People name preferences exceed the review field bounds".into());
            }
        }
        Ok(())
    }
    fn annotation_path(&mut self, path: &str) -> Result<String, String> {
        (self.check)()?;
        self.paths += 1;
        if self.paths > MAX_PATHS {
            return Err("Saved reference inventory exceeds 50000 paths".into());
        }
        if path.contains('|') || path.chars().any(char::is_control) {
            return Err("Saved annotation path needs repair".into());
        }
        key(path)
    }
    fn annotation_reference(
        &mut self,
        index: usize,
        kind: &'static str,
        id: &str,
        name: String,
        history: Option<i64>,
    ) -> Result<(), String> {
        self.add(
            index,
            Reference {
                kind,
                workspace_id: None,
                workspace_name: None,
                name,
                id: id.into(),
                revision: None,
                history_id: history,
                source_snapshot: None,
            },
        )
    }
    pub(super) fn annotation_value(
        &mut self,
        name: &str,
        raw: &str,
        history: Option<i64>,
    ) -> Result<(), String> {
        self.note("Ratings and preferred-copy choices are library-wide saved path metadata, not physical identity, media ownership or permission to remove files");
        self.note("Saved comparison membership does not verify duplicates or unchanged historical contents; unselected aliases and their annotations remain unchecked");
        match name {
            "openphoto.ratings" => {
                for (path, rating) in decode::<serde_json::Number>(raw)? {
                    let rating = rating
                        .as_f64()
                        .filter(|value| {
                            value.is_finite() && value.fract() == 0.0 && (0.0..=5.0).contains(value)
                        })
                        .ok_or("Invalid saved rating")? as u8;
                    let path_key = self.annotation_path(&path)?;
                    let id = format!("{:x}", Sha256::digest(path.as_bytes()));
                    for index in 0..self.keys.len() {
                        (self.check)()?;
                        if self.keys[index].is(&path_key) {
                            let label = if rating == 0 {
                                "Cleared rating".into()
                            } else {
                                format!(
                                    "Rating: {rating} {}",
                                    if rating == 1 { "star" } else { "stars" }
                                )
                            };
                            self.annotation_reference(
                                index,
                                if history.is_some() {
                                    "global_rating_history"
                                } else {
                                    "global_rating"
                                },
                                &id,
                                label,
                                history,
                            )?;
                        }
                    }
                }
            }
            "openphoto.duplicateReview" => {
                for (group, preferred) in decode::<String>(raw)? {
                    let preferred = self.annotation_path(&preferred)?;
                    let mut paths = HashSet::new();
                    for path in group.split('|') {
                        let normalized = self.annotation_path(path)?;
                        if !paths.insert(normalized) {
                            return Err("Ambiguous saved comparison members".into());
                        }
                    }
                    if paths.len() < 2 || !paths.contains(&preferred) {
                        return Err("Saved preferred copy is not a valid comparison member".into());
                    }
                    let id = format!("{:x}", Sha256::digest(group.as_bytes()));
                    for index in 0..self.keys.len() {
                        (self.check)()?;
                        if paths.iter().any(|path| self.keys[index].is(path)) {
                            let chosen = self.keys[index].is(&preferred);
                            let kind = match (chosen, history.is_some()) {
                                (true, false) => "global_keep",
                                (true, true) => "global_keep_history",
                                (false, false) => "global_comparison",
                                (false, true) => "global_comparison_history",
                            };
                            self.annotation_reference(
                                index,
                                kind,
                                &id,
                                if chosen {
                                    "Preferred copy"
                                } else {
                                    "Compared file"
                                }
                                .into(),
                                history,
                            )?;
                        }
                    }
                }
            }
            _ => return Err("Unsupported saved annotation kind".into()),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{selection, settings, ROOT};
    use super::*;
    use rusqlite::params;
    fn put(db: &Connection, name: &str, value: &str) {
        db.execute("INSERT INTO user_data VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![name,value]).unwrap();
    }
    fn history(db: &Connection, id: i64, name: &str, value: &str) {
        db.execute_batch("CREATE TABLE IF NOT EXISTS user_data_history(id INTEGER PRIMARY KEY,key TEXT,value TEXT)").unwrap();
        db.execute(
            "INSERT INTO user_data_history VALUES(?1,?2,?3)",
            params![id, name, value],
        )
        .unwrap();
    }
    fn scan_report(db: &Connection) -> (Impact, String) {
        scan(db, None, &selection(), &|| Ok(())).unwrap()
    }
    #[test]
    fn ratings_including_cleared_values_are_global_lexical_metadata_only() {
        for rating in 0..=5 {
            let db = settings();
            put(
                &db,
                "openphoto.ratings",
                &serde_json::json!({"c:/MEDIA/one.jpg":rating}).to_string(),
            );
            let before = db.total_changes();
            let (report, _) = scan_report(&db);
            let refs = report.items[0]
                .references
                .iter()
                .filter(|r| r.kind == "global_rating")
                .collect::<Vec<_>>();
            assert_eq!(refs.len(), 1);
            assert!(
                refs[0].workspace_id.is_none()
                    && refs[0].workspace_name.is_none()
                    && refs[0].revision.is_none()
                    && refs[0].history_id.is_none()
                    && refs[0].source_snapshot.is_none()
            );
            assert_eq!(refs[0].id.len(), 64);
            if rating == 0 {
                assert_eq!(refs[0].name, "Cleared rating");
            }
            assert!(!report.complete);
            assert_eq!(before, db.total_changes());
        }
    }
    #[test]
    fn selected_comparison_members_do_not_all_become_preferred() {
        let db = settings();
        let first = selection()[0].path.clone();
        let other = format!("{ROOT}\\other.jpg");
        put(
            &db,
            "openphoto.duplicateReview",
            &serde_json::json!({format!("{first}|{other}"):first}).to_string(),
        );
        let mut selected = selection();
        selected.push(
            serde_json::from_value(
                serde_json::json!({"root":ROOT,"path":other,"expected_source_version":"saved"}),
            )
            .unwrap(),
        );
        let before = db.total_changes();
        let (report, _) = scan(&db, None, &selected, &|| Ok(())).unwrap();
        assert!(report.items[0]
            .references
            .iter()
            .any(|r| r.kind == "global_keep" && r.name == "Preferred copy"));
        assert!(report.items[1]
            .references
            .iter()
            .any(|r| r.kind == "global_comparison" && r.name == "Compared file"));
        assert!(report.items[1]
            .references
            .iter()
            .all(|r| r.kind != "global_keep"));
        assert_eq!(before, db.total_changes());
    }
    #[test]
    fn earlier_annotations_are_not_assigned_to_a_current_workspace() {
        let db = settings();
        let path = selection()[0].path.clone();
        put(
            &db,
            "openphoto.ratings",
            &serde_json::json!({&path:0}).to_string(),
        );
        history(
            &db,
            7,
            "openphoto.ratings",
            &serde_json::json!({&path:5}).to_string(),
        );
        history(
            &db,
            8,
            "openphoto.duplicateReview",
            &serde_json::json!({format!("{path}|{ROOT}\\missing.jpg"):path}).to_string(),
        );
        let before = db.total_changes();
        let (report, _) = scan_report(&db);
        for (kind, id) in [("global_rating_history", 7), ("global_keep_history", 8)] {
            let reference = report.items[0]
                .references
                .iter()
                .find(|r| r.kind == kind)
                .unwrap();
            assert_eq!(reference.history_id, Some(id));
            assert!(reference.workspace_id.is_none() && reference.workspace_name.is_none());
        }
        assert_eq!(before, db.total_changes());
    }
    #[test]
    fn supported_envelopes_and_canonical_alias_keys_preserve_distinct_records() {
        let db = settings();
        let path = selection()[0].path.clone();
        put(
            &db,
            "openphoto.ratings",
            &serde_json::json!({"schemaVersion":1,"value":{&path:1,"c:/media/one.jpg":3}})
                .to_string(),
        );
        let report = scan_report(&db).0;
        assert_eq!(
            report.items[0]
                .references
                .iter()
                .filter(|r| r.kind == "global_rating")
                .count(),
            2
        );
        put(&db,"openphoto.duplicateReview",&serde_json::json!({"schemaVersion":1,"value":{format!("{path}|{ROOT}\\other.jpg"):path}}).to_string());
        assert!(scan_report(&db).0.items[0]
            .references
            .iter()
            .any(|r| r.kind == "global_keep"));
    }
    #[test]
    fn malformed_duplicates_future_versions_and_unsafe_paths_fail_without_writes() {
        for (name, raw) in [
            (
                "openphoto.ratings",
                r#"{"C:/Media/one.jpg":5,"C:/Media/one.jpg":1}"#,
            ),
            (
                "openphoto.ratings",
                r#"{"schemaVersion":1,"value":{"C:/Media/one.jpg":5,"C:/Media/one.jpg":1}}"#,
            ),
            ("openphoto.ratings", r#"{"schemaVersion":2,"value":{}}"#),
            ("openphoto.ratings", r#"{"relative.jpg":5}"#),
            ("openphoto.ratings", r#"{"C:/Media/../one.jpg":5}"#),
            ("openphoto.ratings", r#"{"C:/Media/one.jpg":6}"#),
            ("openphoto.ratings", r#"{"C:/Media/one.jpg":-1}"#),
            ("openphoto.ratings", r#"{"C:/Media/one.jpg":1.5}"#),
            ("openphoto.ratings", r#"{"C:/Media/one.jpg":true}"#),
            (
                "openphoto.duplicateReview",
                r#"{"C:/Media/one.jpg":"C:/Media/one.jpg"}"#,
            ),
            (
                "openphoto.duplicateReview",
                r#"{"C:/Media/one.jpg|c:/media/one.jpg":"C:/Media/one.jpg"}"#,
            ),
            (
                "openphoto.duplicateReview",
                r#"{"C:/Media/one.jpg|C:/Media/other.jpg":"C:/Media/foreign.jpg"}"#,
            ),
            (
                "openphoto.duplicateReview",
                r#"{"C:/Media/one.jpg|relative.jpg":"C:/Media/one.jpg"}"#,
            ),
            (
                "openphoto.duplicateReview",
                r#"{"C:/Media/one.jpg|C:/Media/other.jpg":false}"#,
            ),
        ] {
            let db = settings();
            put(&db, name, raw);
            let before = db.total_changes();
            assert!(scan(&db, None, &selection(), &|| Ok(())).is_err(), "{raw}");
            assert_eq!(before, db.total_changes());
        }
    }
    #[test]
    fn unrelated_changes_key_removal_and_history_changes_affect_freshness() {
        let db = settings();
        let (_, missing) = scan_report(&db);
        put(&db, "openphoto.ratings", r#"{"C:/Other/unselected.jpg":3}"#);
        let (_, a) = scan_report(&db);
        assert_ne!(missing, a);
        put(&db, "openphoto.ratings", r#"{"C:/Other/unselected.jpg":4}"#);
        let (_, b) = scan_report(&db);
        assert_ne!(a, b);
        put(
            &db,
            "openphoto.duplicateReview",
            r#"{"C:/Other/a.jpg|C:/Other/b.jpg":"C:/Other/a.jpg"}"#,
        );
        let (_, c) = scan_report(&db);
        assert_ne!(b, c);
        put(
            &db,
            "openphoto.duplicateReview",
            r#"{"C:/Other/a.jpg|C:/Other/b.jpg":"C:/Other/b.jpg"}"#,
        );
        let (_, d) = scan_report(&db);
        assert_ne!(c, d);
        history(&db, 1, "openphoto.ratings", r#"{"C:/Other/earlier.jpg":5}"#);
        let (_, e) = scan_report(&db);
        assert_ne!(d, e);
        db.execute("DELETE FROM user_data_history", []).unwrap();
        assert_ne!(e, scan_report(&db).1);
        db.execute("DELETE FROM user_data WHERE key='openphoto.ratings'", [])
            .unwrap();
        assert_ne!(d, scan_report(&db).1);
    }
    #[test]
    fn current_and_historical_row_bounds_apply_before_payload_loading() {
        for earlier in [false, true] {
            let db = settings();
            let large = "x".repeat(MAX_ROW + 1);
            if earlier {
                history(&db, 1, "openphoto.ratings", &large);
            } else {
                put(&db, "openphoto.ratings", &large);
            }
            let before = db.total_changes();
            assert!(scan(&db, None, &selection(), &|| Ok(()))
                .unwrap_err()
                .contains("budget"));
            assert_eq!(before, db.total_changes());
        }
    }
    #[test]
    fn annotation_history_uses_shared_record_and_candidate_limits() {
        let db = settings();
        for id in 1..=1001 {
            history(
                &db,
                id,
                "openphoto.ratings",
                r#"{"C:/Other/unselected.jpg":3}"#,
            );
        }
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("1000"));
        let db = settings();
        for id in 1..=257 {
            history(&db, id, "openphoto.ratings", r#"{"C:/Media/one.jpg":3}"#);
        }
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("256"));
    }
    #[test]
    fn annotations_and_collections_share_the_path_budget() {
        let db = settings();
        put(&db,"openphoto.collections",&serde_json::json!([{"id":"album","workspaceId":"one","name":"Album","paths":vec!["C:/Other/unselected.jpg";49_999]}]).to_string());
        put(&db, "openphoto.ratings", r#"{"C:/Other/rated.jpg":5}"#);
        scan_report(&db);
        put(
            &db,
            "openphoto.duplicateReview",
            r#"{"C:/Other/a.jpg|C:/Other/b.jpg":"C:/Other/a.jpg"}"#,
        );
        assert!(scan(&db, None, &selection(), &|| Ok(()))
            .unwrap_err()
            .contains("50000"));
    }
    #[test]
    fn cancellation_does_not_repair_or_drop_annotation_values() {
        use std::cell::Cell;
        let db = settings();
        let values = (0..60)
            .map(|i| (format!("C:/Other/{i}.jpg"), 5))
            .collect::<BTreeMap<_, _>>();
        put(
            &db,
            "openphoto.ratings",
            &serde_json::to_string(&values).unwrap(),
        );
        let count = Cell::new(0);
        let (_, before) = scan(&db, None, &selection(), &|| {
            count.set(count.get() + 1);
            Ok(())
        })
        .unwrap();
        let stop = count.get() / 2;
        count.set(0);
        let changes = db.total_changes();
        assert_eq!(
            scan(&db, None, &selection(), &|| {
                count.set(count.get() + 1);
                if count.get() >= stop {
                    Err("fixture cancellation".into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err(),
            "fixture cancellation"
        );
        assert_eq!(before, scan_report(&db).1);
        assert_eq!(changes, db.total_changes());
    }
}
