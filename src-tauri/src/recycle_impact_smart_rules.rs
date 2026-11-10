//! Saved filter criteria only. Do not infer evaluated membership or media ownership.
use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Rule {
    id: String,
    workspace_id: String,
    name: String,
    min_rating: f64,
    #[serde(rename = "type")]
    media_type: String,
    #[serde(rename = "minMB")]
    min_mb: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    #[serde(rename = "schemaVersion")]
    version: u64,
    value: Vec<Rule>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum SavedRules {
    Bare(Vec<Rule>),
    Versioned(Envelope),
}
impl Scan<'_> {
    pub(super) fn smart_rule_values(&mut self, raw: &str) -> Result<(), String> {
        let rules = match serde_json::from_str::<SavedRules>(raw)
            .map_err(|_| "Saved smart-filter rules are malformed or unsupported")?
        {
            SavedRules::Bare(rules) => rules,
            SavedRules::Versioned(saved) if saved.version == 1 => saved.value,
            _ => return Err("Unsupported saved smart-filter version".into()),
        };
        self.note("Saved smart filters and retained rules contain criteria and workspace IDs, not member paths; current/historical membership, removed owners and file usage remain unchecked");
        self.note("Smart-filter names, IDs and criteria are fingerprinted locally and are not included in candidate responses; no filter is evaluated by this review");
        let mut seen = HashSet::new();
        for rule in rules {
            self.entry()?;
            if rule.id.is_empty()
                || rule.id.len() > 120
                || rule.workspace_id.len() > 120
                || rule.name.len() > 1024
                || !seen.insert(rule.id)
                || !rule.min_rating.is_finite()
                || rule.min_rating.fract() != 0.0
                || !(0.0..=5.0).contains(&rule.min_rating)
                || !rule.min_mb.is_finite()
                || rule.min_mb < 0.0
                || !matches!(rule.media_type.as_str(), "all" | "photo" | "video")
            {
                return Err("Saved smart-filter criteria or identities are invalid, duplicated or exceed review bounds".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{selection, settings};
    use super::*;
    fn rule() -> serde_json::Value {
        serde_json::json!({"id":"private-rule","workspaceId":"removed","name":"Private rule name","minRating":0,"type":"all","minMB":0})
    }
    fn store(db: &Connection, raw: &str) {
        db.execute(
            "INSERT OR REPLACE INTO user_data VALUES('openphoto.smartRules',?1)",
            [raw],
        )
        .unwrap();
    }
    fn inspect(db: &Connection) -> Result<(Impact, String), String> {
        scan(db, None, &selection(), &|| Ok(()))
    }
    #[test]
    fn saved_criteria_are_private_unmapped_metadata_even_for_path_like_ids() {
        for envelope in [false, true] {
            for media_type in ["all", "photo", "video"] {
                let db = settings();
                let count = inspect(&db).unwrap().0.items[0].references.len();
                let mut value = rule();
                value["id"] = serde_json::json!(selection()[0].path);
                value["type"] = serde_json::json!(media_type);
                let values = serde_json::json!([value]);
                store(
                    &db,
                    &if envelope {
                        serde_json::json!({"schemaVersion":1,"value":values}).to_string()
                    } else {
                        values.to_string()
                    },
                );
                let changes = db.total_changes();
                let (impact, _) = inspect(&db).unwrap();
                assert!(!impact.complete);
                assert_eq!(count, impact.items[0].references.len());
                let json = serde_json::to_string(&impact).unwrap();
                assert!(!json.contains("Private rule name"));
                assert!(json.contains("not member paths"));
                assert_eq!(changes, db.total_changes());
            }
        }
    }
    #[test]
    fn every_criterion_identity_and_format_change_affects_freshness() {
        let db = settings();
        store(&db, &serde_json::json!([rule()]).to_string());
        let before = inspect(&db).unwrap().1;
        for (field, value) in [
            ("id", serde_json::json!("changed")),
            ("workspaceId", serde_json::json!("other")),
            ("name", serde_json::json!("Changed private name")),
            ("minRating", serde_json::json!(5)),
            ("minMB", serde_json::json!(1.5)),
            ("type", serde_json::json!("video")),
        ] {
            let mut next = rule();
            next[field] = value;
            store(&db, &serde_json::json!([next]).to_string());
            assert_ne!(before, inspect(&db).unwrap().1, "{field}");
        }
        let raw = serde_json::json!([rule()]).to_string();
        store(&db, &format!(" {raw}"));
        assert_ne!(before, inspect(&db).unwrap().1);
        store(
            &db,
            &serde_json::json!({"schemaVersion":1,"value":[rule()]}).to_string(),
        );
        assert_ne!(before, inspect(&db).unwrap().1);
    }
    #[test]
    fn missing_empty_present_and_retained_rule_records_remain_distinct() {
        let db = settings();
        let missing = inspect(&db).unwrap().1;
        store(&db, "[]");
        let empty = inspect(&db).unwrap().1;
        assert_ne!(missing, empty);
        store(&db, &serde_json::json!([rule()]).to_string());
        assert_ne!(empty, inspect(&db).unwrap().1);
        db.execute_batch(
            "CREATE TABLE user_data_history(id INTEGER PRIMARY KEY,key TEXT,value TEXT)",
        )
        .unwrap();
        let initial = inspect(&db).unwrap().1;
        db.execute(
            "INSERT INTO user_data_history VALUES(7,'openphoto.smartRules',?1)",
            [serde_json::json!([rule()]).to_string()],
        )
        .unwrap();
        let retained = inspect(&db).unwrap();
        assert_ne!(initial, retained.1);
        assert!(!serde_json::to_string(&retained.0)
            .unwrap()
            .contains("Private rule name"));
        db.execute("UPDATE user_data_history SET value='null'", [])
            .unwrap();
        assert!(inspect(&db).is_err());
        db.execute("DELETE FROM user_data_history", []).unwrap();
        assert_eq!(initial, inspect(&db).unwrap().1);
    }
    #[test]
    fn malformed_future_duplicate_and_unknown_rule_formats_refuse_without_repair() {
        let duplicate = serde_json::json!([rule(), rule()]).to_string();
        for raw in ["{}","null","[null]","[{\"id\":\"a\",\"id\":\"b\",\"workspaceId\":\"w\",\"name\":\"n\",\"minRating\":0,\"type\":\"all\",\"minMB\":0}]","{\"schemaVersion\":2,\"value\":[]}","{\"schemaVersion\":1,\"value\":[],\"unknown\":1}",&duplicate] {let db=settings();store(&db,raw);let changes=db.total_changes();assert!(inspect(&db).is_err());assert_eq!(changes,db.total_changes());assert_eq!(db.query_row("SELECT value FROM user_data WHERE key='openphoto.smartRules'",[],|r|r.get::<_,String>(0)).unwrap(),raw);}
        let db = settings();
        let mut value = rule();
        value["unknown"] = serde_json::json!(true);
        store(&db, &serde_json::json!([value]).to_string());
        assert!(inspect(&db).is_err());
    }
    #[test]
    fn invalid_criteria_and_field_bounds_are_rejected() {
        for (field, value) in [
            ("id", serde_json::json!("")),
            ("id", serde_json::json!("x".repeat(121))),
            ("workspaceId", serde_json::json!("x".repeat(121))),
            ("name", serde_json::json!("x".repeat(1025))),
            ("minRating", serde_json::json!(-1)),
            ("minRating", serde_json::json!(5.5)),
            ("minRating", serde_json::json!(6)),
            ("minRating", serde_json::json!("5")),
            ("minMB", serde_json::json!(-0.1)),
            ("minMB", serde_json::Value::Null),
            ("type", serde_json::json!("Photo")),
        ] {
            let db = settings();
            let mut item = rule();
            item[field] = value;
            store(&db, &serde_json::json!([item]).to_string());
            assert!(inspect(&db).is_err(), "{field}");
        }
        let db = settings();
        store(&db, &format!("{}[]", " ".repeat(MAX_ROW)));
        assert!(inspect(&db).is_err());
    }
    #[test]
    fn valid_numeric_boundaries_unknown_owners_and_opaque_names_are_preserved() {
        let db = settings();
        let mut value = rule();
        value["id"] = serde_json::json!("i".repeat(120));
        value["workspaceId"] = serde_json::json!("");
        value["name"] = serde_json::json!("\u{0000}\n東京");
        value["minRating"] = serde_json::json!(5.0);
        value["minMB"] = serde_json::json!(1e308);
        store(&db, &serde_json::json!([value]).to_string());
        inspect(&db).unwrap();
    }
    #[test]
    fn rules_and_history_share_record_and_byte_budgets() {
        let db = settings();
        let rules = (0..1001)
            .map(|i| {
                let mut r = rule();
                r["id"] = serde_json::json!(format!("r{i}"));
                r
            })
            .collect::<Vec<_>>();
        store(&db, &serde_json::to_string(&rules).unwrap());
        assert!(inspect(&db).unwrap_err().contains("1000 saved records"));
        let db = settings();
        store(&db, &serde_json::to_string(&rules[..600]).unwrap());
        db.execute_batch(
            "CREATE TABLE user_data_history(id INTEGER PRIMARY KEY,key TEXT,value TEXT)",
        )
        .unwrap();
        db.execute(
            "INSERT INTO user_data_history VALUES(1,'openphoto.smartRules',?1)",
            [serde_json::to_string(&rules[..400]).unwrap()],
        )
        .unwrap();
        assert!(inspect(&db).unwrap_err().contains("1000 saved records"));
        let db = settings();
        let raw = format!("{}[]", " ".repeat(MAX_ROW - 10));
        store(&db, &raw);
        db.execute_batch(
            "CREATE TABLE user_data_history(id INTEGER PRIMARY KEY,key TEXT,value TEXT)",
        )
        .unwrap();
        for id in 1..=5 {
            db.execute(
                "INSERT INTO user_data_history VALUES(?1,'openphoto.smartRules',?2)",
                rusqlite::params![id, raw],
            )
            .unwrap();
        }
        assert!(inspect(&db).unwrap_err().contains("budget"));
    }
    #[test]
    fn cancellation_is_checked_between_saved_rules() {
        use std::cell::Cell;
        let db = settings();
        store(&db, &serde_json::json!([rule()]).to_string());
        let calls = Cell::new(0);
        scan(&db, None, &selection(), &|| {
            calls.set(calls.get() + 1);
            Ok(())
        })
        .unwrap();
        for stop in 1..=calls.get() {
            let at = Cell::new(0);
            assert_eq!(
                scan(&db, None, &selection(), &|| {
                    at.set(at.get() + 1);
                    if at.get() == stop {
                        Err("smart rule fixture cancelled".into())
                    } else {
                        Ok(())
                    }
                })
                .unwrap_err(),
                "smart rule fixture cancelled"
            );
        }
    }
}
