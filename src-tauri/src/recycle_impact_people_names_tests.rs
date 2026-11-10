use super::tests::{selection, settings};
use super::*;
fn store(db: &Connection, raw: &str) {
    db.execute(
        "INSERT OR REPLACE INTO user_data VALUES('openphoto.peopleNames',?1)",
        [raw],
    )
    .unwrap();
}
fn inspect(db: &Connection) -> Result<(Impact, String), String> {
    scan(db, None, &selection(), &|| Ok(()))
}
#[test]
fn legacy_names_are_private_unmapped_metadata_for_bare_and_v1_settings() {
    for envelope in [false, true] {
        let db = settings();
        let baseline = inspect(&db).unwrap().0.items[0].references.len();
        let names = serde_json::json!({selection()[0].path.clone():"Private legacy name","":"","legacy-id":"line\n\u{0000}東京","oversized-import-name":"x".repeat(201)});
        store(
            &db,
            &if envelope {
                serde_json::json!({"schemaVersion":1,"value":names}).to_string()
            } else {
                names.to_string()
            },
        );
        let changes = db.total_changes();
        let impact = inspect(&db).unwrap().0;
        assert_eq!(impact.items[0].references.len(), baseline);
        assert!(!impact.complete);
        let json = serde_json::to_string(&impact).unwrap();
        for private in ["Private legacy name", "legacy-id", "oversized-import-name"] {
            assert!(!json.contains(private));
        }
        assert!(impact
            .limitations
            .iter()
            .any(|s| s.contains("opaque IDs are not mapped")));
        assert_eq!(changes, db.total_changes());
    }
}
#[test]
fn missing_empty_changed_keys_names_and_formatting_have_distinct_fingerprints() {
    let db = settings();
    let mut previous = inspect(&db).unwrap().1;
    for raw in [
        "{}",
        "{\"p\":\"One\"}",
        "{\"p\":\"Two\"}",
        "{\"q\":\"Two\"}",
        " {\"q\":\"Two\"}",
        "{\"schemaVersion\":1,\"value\":{\"q\":\"Two\"}}",
        "{}",
    ] {
        store(&db, raw);
        let next = inspect(&db).unwrap().1;
        assert_ne!(previous, next);
        previous = next;
    }
}
#[test]
fn retained_name_history_is_private_validated_and_freshness_sensitive() {
    let db = settings();
    db.execute_batch("CREATE TABLE user_data_history(id INTEGER PRIMARY KEY,key TEXT,value TEXT)")
        .unwrap();
    let empty = inspect(&db).unwrap().1;
    db.execute("INSERT INTO user_data_history VALUES(7,'openphoto.peopleNames','{\"old-person\":\"Private earlier name\"}')",[]).unwrap();
    let (impact, first) = inspect(&db).unwrap();
    assert_ne!(empty, first);
    assert!(!serde_json::to_string(&impact)
        .unwrap()
        .contains("Private earlier name"));
    db.execute(
        "UPDATE user_data_history SET value='{\"old-person\":\"Private changed name\"}'",
        [],
    )
    .unwrap();
    let changed = inspect(&db).unwrap().1;
    assert_ne!(first, changed);
    db.execute("UPDATE user_data_history SET value='[]'", [])
        .unwrap();
    assert!(inspect(&db).is_err());
    db.execute("DELETE FROM user_data_history", []).unwrap();
    assert_eq!(empty, inspect(&db).unwrap().1);
}
#[test]
fn malformed_future_duplicate_and_nonstring_name_maps_fail_without_repair() {
    for raw in [
        "[]",
        "null",
        "{\"p\":4}",
        "{\"p\":\"a\",\"p\":\"b\"}",
        "{\"schemaVersion\":2,\"value\":{}}",
        "{\"schemaVersion\":\"private\"}",
        "{\"schemaVersion\":1,\"value\":{},\"unknown\":1}",
        "{\"schemaVersion\":1,\"value\":{\"p\":\"a\",\"p\":\"b\"}}",
    ] {
        let db = settings();
        store(&db, raw);
        let changes = db.total_changes();
        assert!(inspect(&db).is_err(), "{raw}");
        assert_eq!(changes, db.total_changes());
        assert_eq!(
            db.query_row(
                "SELECT value FROM user_data WHERE key='openphoto.peopleNames'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            raw
        );
    }
}
#[test]
fn bounded_opaque_keys_names_and_raw_settings_are_enforced() {
    let db = settings();
    store(
        &db,
        &serde_json::json!({"i".repeat(1024):"n".repeat(4096)}).to_string(),
    );
    inspect(&db).unwrap();
    for raw in [
        serde_json::json!({"i".repeat(1025):"name"}).to_string(),
        serde_json::json!({"id":"n".repeat(4097)}).to_string(),
        format!("{}{{}}", " ".repeat(MAX_ROW)),
    ] {
        store(&db, &raw);
        assert!(inspect(&db).is_err());
    }
}
#[test]
fn current_and_retained_names_share_record_and_encoded_byte_budgets() {
    let db = settings();
    let map = (0..1001)
        .map(|i| (format!("p{i}"), "name"))
        .collect::<BTreeMap<_, _>>();
    store(&db, &serde_json::to_string(&map).unwrap());
    assert!(inspect(&db).unwrap_err().contains("1000 saved records"));
    let db = settings();
    let current = (0..600)
        .map(|i| (format!("p{i}"), "name"))
        .collect::<BTreeMap<_, _>>();
    let history = (0..400)
        .map(|i| (format!("p{i}"), "name"))
        .collect::<BTreeMap<_, _>>();
    store(&db, &serde_json::to_string(&current).unwrap());
    db.execute_batch("CREATE TABLE user_data_history(id INTEGER PRIMARY KEY,key TEXT,value TEXT)")
        .unwrap();
    db.execute(
        "INSERT INTO user_data_history VALUES(1,'openphoto.peopleNames',?1)",
        [serde_json::to_string(&history).unwrap()],
    )
    .unwrap();
    assert!(inspect(&db).unwrap_err().contains("1000 saved records"));
    let db = settings();
    let map = (0..210)
        .map(|i| (format!("p{i}"), "\\".repeat(4096)))
        .collect::<BTreeMap<_, _>>();
    let raw = serde_json::to_string(&map).unwrap();
    assert!(raw.len() < MAX_ROW);
    store(&db, &raw);
    db.execute_batch("CREATE TABLE user_data_history(id INTEGER PRIMARY KEY,key TEXT,value TEXT)")
        .unwrap();
    for id in [1, 2] {
        db.execute(
            "INSERT INTO user_data_history VALUES(?1,'openphoto.peopleNames',?2)",
            rusqlite::params![id, raw],
        )
        .unwrap();
    }
    assert!(inspect(&db).unwrap_err().contains("budget"));
}
#[test]
fn cancellation_is_observed_for_private_name_entries() {
    use std::cell::Cell;
    let db = settings();
    store(&db, "{\"a\":\"One\",\"b\":\"Two\"}");
    let count = Cell::new(0);
    scan(&db, None, &selection(), &|| {
        count.set(count.get() + 1);
        Ok(())
    })
    .unwrap();
    for stop in 1..=count.get() {
        let at = Cell::new(0);
        assert_eq!(
            scan(&db, None, &selection(), &|| {
                at.set(at.get() + 1);
                if at.get() == stop {
                    Err("name fixture cancelled".into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err(),
            "name fixture cancelled"
        );
    }
}
