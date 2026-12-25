use super::{
    date::{FamilyDate, Qualifier},
    profiles::*,
    store::Store,
    store_tests::Fixture,
    *,
};
use serde_json::{json, Value};

/// A tree in a disposable folder. Changes are written as the view sends them.
pub(super) struct Family {
    pub(super) fixture: Fixture,
    pub(super) settings: Connection,
    pub(super) dataset: String,
}

impl Family {
    pub(super) fn new() -> Self {
        let fixture = Fixture::new();
        let settings = fixture.settings();
        let root = fixture.root();
        let store = Store::new(&root, &settings, "one");
        store.create().unwrap();
        let dataset = store.add_dataset("Fictional").unwrap().value;
        Self {
            fixture,
            settings,
            dataset,
        }
    }
    pub(super) fn with<T>(&self, work: impl FnOnce(&Store<'_>) -> T) -> T {
        let root = self.fixture.root();
        work(&Store::new(&root, &self.settings, "one"))
    }
    pub(super) fn person(&self, name: &str) -> String {
        self.with(|store| store.add_person(&self.dataset, name))
            .unwrap()
            .value
    }
    pub(super) fn try_in(&self, dataset: &str, change: Value) -> Result<String, Error> {
        let change = serde_json::from_value(change).unwrap();
        self.with(|store| store.change(dataset, &change))
            .map(|id| id.value)
    }
    fn attempt(&self, change: Value) -> Result<String, Error> {
        self.try_in(&self.dataset, change)
    }
    pub(super) fn change(&self, change: Value) -> String {
        self.attempt(change).unwrap()
    }
    /// The refused change must also leave every table as it was.
    pub(super) fn refused(&self, change: Value) -> Error {
        let before = self.dump();
        let error = self.attempt(change.clone()).expect_err(&change.to_string());
        assert_eq!(self.dump(), before, "{change}");
        error
    }
    fn profile(&self, person: &str) -> Profile {
        self.with(|store| store.query(|db| profile(db, &self.dataset, person)))
            .unwrap()
            .value
            .unwrap()
    }
    fn people(&self, text: &str) -> Vec<String> {
        self.with(|store| store.query(|db| people(db, &self.dataset, text, false, 0)))
            .unwrap()
            .value
            .people
            .into_iter()
            .map(|person| person.name)
            .collect()
    }
    pub(super) fn dump(&self) -> Vec<String> {
        self.with(|store| store.query(dump)).unwrap().value
    }
}

/// Every row of every table, as text.
pub(super) fn dump(db: &Connection) -> rusqlite::Result<Vec<String>> {
    let tables: Vec<String> = db
        .prepare("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut lines = Vec::new();
    for table in tables {
        let mut statement = db.prepare(&format!("SELECT * FROM {table} ORDER BY 1,2"))?;
        let columns = statement.column_count();
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let values: Vec<rusqlite::types::Value> = (0..columns)
                .map(|column| row.get(column))
                .collect::<rusqlite::Result<_>>()?;
            lines.push(format!("{table} {values:?}"));
        }
    }
    Ok(lines)
}

fn parent(parent: &str, child: &str, kind: &str) -> Value {
    json!({"change":"parent_link","parent":parent,"child":child,"kind":kind,"detail":"","certainty":"certain"})
}
pub(super) fn couple(
    one: &str,
    other: &str,
    kind: &str,
    started: Value,
    ended: Value,
    ending: &str,
) -> Value {
    json!({"change":"partnership","people":[one,other],"kind":kind,"started":started,"ended":ended,"ending":ending,"detail":"","certainty":"certain"})
}
pub(super) fn exact(start: &str) -> Value {
    json!({"qualifier":"exact","start":start})
}
pub(super) fn merge(person: &str, into: &str) -> Value {
    json!({"change":"merge","person":person,"into":into})
}
pub(super) fn unmerge(person: &str) -> Value {
    json!({"change":"unmerge","person":person})
}
pub(super) fn archive(record: &str, id: &str, revision: i64, archived: bool) -> Value {
    json!({"change":"archive","record":record,"edit":{"id":id,"revision":revision},"archived":archived})
}

#[test]
fn partial_and_approximate_dates_keep_only_what_is_known() {
    let date = |qualifier, start: &str, end: Option<&str>| FamilyDate {
        qualifier,
        start: start.into(),
        end: end.map(Into::into),
    };
    use Qualifier::*;
    let db = Connection::open_in_memory().unwrap();
    for (valid, text) in [
        (date(Exact, "1890", None), "1890"),
        (date(Exact, "1890-05", None), "1890-05"),
        (date(Exact, "2000-02-29", None), "2000-02-29"),
        (date(About, "1890", None), "about 1890"),
        (date(Before, "1890-05-02", None), "before 1890-05-02"),
        (date(After, "0987", None), "after 0987"),
        (
            date(Between, "1890", Some("1895-06")),
            "between 1890 and 1895-06",
        ),
    ] {
        assert!(valid.is_valid(), "{text}");
        assert_eq!(valid.to_string(), text);
        let read: FamilyDate = db
            .query_row("SELECT ?1", [&valid], |row| row.get(0))
            .unwrap();
        assert_eq!(read, valid);
    }
    for invalid in [
        "",
        "189",
        "18900",
        "0000",
        "1890-00",
        "1890-13",
        "1890-5",
        "1890-02-30",
        "1900-02-29",
        "1890-05-00",
        "1890-05-02-01",
        "+890",
        "about 1890",
        "1890 ",
        "１８９０",
    ] {
        assert!(!date(Exact, invalid, None).is_valid(), "{invalid}");
    }
    assert!(!date(Exact, "1890", Some("1891")).is_valid());
    assert!(!date(Between, "1890", None).is_valid());
    assert!(!date(Between, "1895", Some("1890")).is_valid());
    for stored in ["sometime 1890", "between 1890", "about", "1890 and 1891"] {
        assert!(db
            .query_row("SELECT ?1", [stored], |row| row.get::<_, FamilyDate>(0))
            .is_err());
    }
    // Overlapping possibilities are never called contradictory.
    let after = |one: &FamilyDate, other: &FamilyDate| one.certainly_after(other);
    assert!(after(
        &date(Exact, "1891", None),
        &date(Exact, "1890", None)
    ));
    assert!(!after(
        &date(Exact, "1890-06", None),
        &date(Exact, "1890", None)
    ));
    assert!(!after(
        &date(About, "1891", None),
        &date(Exact, "1890", None)
    ));
    assert!(after(
        &date(After, "1890", None),
        &date(Before, "1890", None)
    ));
    assert!(!after(
        &date(Before, "1950", None),
        &date(Exact, "1890", None)
    ));
}

#[test]
fn a_profile_keeps_names_dates_places_sources_and_certainty() {
    let family = Family::new();
    let avery = family.person("Avery Fictional");
    family.change(json!({"change":"person","edit":{"id":avery,"revision":1},"name":" Avery Example ","biography":"Invented for a test."}));
    let birth_name = family.change(json!({"change":"name","person":avery,"kind":"birth","value":"Avery Früh","certainty":"probable"}));
    let residence = family.change(json!({"change":"fact","person":avery,"kind":"residence","date":null,"place":"Fictional Harbor","detail":"","certainty":"unknown"}));
    let birth = family.change(json!({"change":"fact","person":avery,"kind":"birth","date":{"qualifier":"between","start":"1890","end":"1892"},"place":"Example Town","detail":"Two records differ.","certainty":"disputed"}));
    let source =
        family.change(json!({"change":"source","title":"Invented parish book","detail":"Shelf 3"}));
    family.change(json!({"change":"citation","source":source,"record":"fact","target":birth,"detail":"Page 12"}));

    let profile = family.profile(&avery);
    assert_eq!(
        (profile.person.name.as_str(), profile.person.revision),
        ("Avery Example", 2)
    );
    assert_eq!(profile.person.biography, "Invented for a test.");
    assert_eq!(
        (&profile.names[0].id, profile.names[0].certainty),
        (&birth_name, Certainty::Probable)
    );
    // Dated facts come first.
    assert_eq!(
        profile
            .facts
            .iter()
            .map(|fact| &fact.id)
            .collect::<Vec<_>>(),
        [&birth, &residence]
    );
    let fact = &profile.facts[0];
    assert_eq!(
        fact.date.as_ref().unwrap().to_string(),
        "between 1890 and 1892"
    );
    assert_eq!(fact.certainty, Certainty::Disputed);
    assert_eq!(
        (
            fact.citations[0].title.as_str(),
            fact.citations[0].detail.as_str()
        ),
        ("Invented parish book", "Page 12")
    );
    // Found by another name, in any letter case.
    assert_eq!(family.people("FRÜH"), ["Avery Example"]);
    assert!(family.people("%").is_empty());

    let refusals = [
        json!({"change":"fact","person":avery,"kind":"death","date":exact("1890-02-30"),"place":"","detail":"","certainty":"certain"}),
        json!({"change":"name","person":avery,"kind":"other","value":"  ","certainty":"certain"}),
        json!({"change":"name","person":"nobody","kind":"other","value":"Name","certainty":"certain"}),
        json!({"change":"person","edit":{"id":avery,"revision":2},"name":"Avery","biography":"x".repeat(20_001)}),
        json!({"change":"citation","source":source,"record":"person","target":avery,"detail":""}),
        json!({"change":"citation","source":source,"record":"name","target":birth,"detail":""}),
    ];
    for refusal in refusals {
        assert_eq!(family.refused(refusal).code, Code::InvalidRecord);
    }
    // Nothing in the ordinary schema holds medical data.
    let columns = family
        .with(|store| store.query(|db| {
            db.prepare("SELECT lower(m.name||'.'||c.name) FROM sqlite_schema m, pragma_table_info(m.name) c WHERE m.type='table'")?
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()
        }))
        .unwrap()
        .value;
    assert!(columns.len() > 60);
    for word in [
        "health", "medical", "disease", "diagnos", "cause", "gene_", "face", "media",
    ] {
        assert!(
            !columns.iter().any(|column| column.contains(word)),
            "{word}"
        );
    }
}

#[test]
fn an_older_view_cannot_overwrite_a_newer_edit() {
    let family = Family::new();
    let avery = family.person("Avery");
    let casey = family.person("Casey");
    let edit = |name: &str, revision: i64| json!({"change":"person","edit":{"id":avery,"revision":revision},"name":name,"biography":""});
    family.change(edit("Avery One", 1));
    assert_eq!(
        family.refused(edit("Avery Two", 1)).code,
        Code::RecordChanged
    );
    family.change(edit("Avery Two", 2));

    let name = family.change(
        json!({"change":"name","person":avery,"kind":"other","value":"Ave","certainty":"certain"}),
    );
    let rename = |person: &str, revision: i64| json!({"change":"name","edit":{"id":name,"revision":revision},"person":person,"kind":"nickname","value":"Av","certainty":"certain"});
    // An edit cannot quietly move a record to somebody else.
    assert_eq!(family.refused(rename(&casey, 1)).code, Code::RecordChanged);
    family.change(rename(&avery, 1));

    family.change(archive("name", &name, 2, true));
    assert!(family.profile(&avery).names[0].archived);
    assert_eq!(family.refused(rename(&avery, 3)).code, Code::RecordChanged);
    assert_eq!(
        family.refused(archive("name", &name, 3, true)).code,
        Code::RecordChanged
    );
    family.change(archive("name", &name, 3, false));
    assert_eq!(family.profile(&avery).names[0].value, "Av");

    family.change(archive("person", &avery, 3, true));
    assert_eq!(family.people(""), ["Casey"]);
    assert_eq!(family.profile(&avery).names.len(), 1);
    assert_eq!(
        family.refused(parent(&avery, &casey, "biological")).code,
        Code::InvalidRecord
    );
    family.change(archive("person", &avery, 4, false));
    assert_eq!(family.people(""), ["Avery Two", "Casey"]);
}

#[test]
fn blended_families_keep_every_kind_of_parent_and_partnership() {
    let family = Family::new();
    let [child, birth, adoptive, step, guardian] =
        ["Child", "Birth", "Adoptive", "Step", "Guardian"].map(|name| family.person(name));
    family.change(parent(&birth, &child, "biological"));
    let mut adoption = parent(&adoptive, &child, "adoptive");
    adoption["started"] = json!({"qualifier":"about","start":"1950"});
    family.change(adoption);
    family.change(parent(&step, &child, "step"));
    family.change(parent(&guardian, &child, "guardian"));
    // A grown child may later become the guardian of a parent, more than once.
    family.change(parent(&child, &birth, "guardian"));
    family.change(parent(&child, &birth, "guardian"));
    // Married, divorced and married again.
    let divorced = couple(
        &step,
        &birth,
        "marriage",
        exact("1940"),
        exact("1945"),
        "divorce",
    );
    let first = family.change(divorced);
    family.change(couple(
        &birth,
        &step,
        "marriage",
        exact("1955"),
        Value::Null,
        "none",
    ));
    family.change(couple(
        &birth,
        &adoptive,
        "partnership",
        Value::Null,
        Value::Null,
        "unknown",
    ));

    let profile = family.profile(&child);
    let parents: Vec<_> = profile
        .parents
        .iter()
        .map(|link| (link.relative.name.as_str(), link.kind))
        .collect();
    assert_eq!(
        parents,
        [
            ("Adoptive", ParentKind::Adoptive),
            ("Birth", ParentKind::Biological),
            ("Guardian", ParentKind::Guardian),
            ("Step", ParentKind::Step),
        ]
    );
    assert_eq!(profile.children.len(), 2);
    let couples = family.profile(&birth).partnerships;
    let summary: Vec<_> = couples
        .iter()
        .map(|item| (item.relative.name.as_str(), item.kind, item.ending))
        .collect();
    assert_eq!(
        summary,
        [
            ("Step", PartnerKind::Marriage, Ending::Divorce),
            ("Step", PartnerKind::Marriage, Ending::None),
            ("Adoptive", PartnerKind::Partnership, Ending::Unknown),
        ]
    );
    assert_eq!(couples[0].id, first);

    for refusal in [
        parent(&birth, &child, "biological"),
        parent(&child, &child, "guardian"),
        couple(&birth, &birth, "marriage", Value::Null, Value::Null, "none"),
        couple(
            &birth,
            &step,
            "marriage",
            exact("1950"),
            exact("1949"),
            "divorce",
        ),
        // An end date needs a reason, even if the reason is unknown.
        couple(
            &birth,
            &step,
            "marriage",
            exact("1950"),
            exact("1951"),
            "none",
        ),
    ] {
        assert_eq!(family.refused(refusal).code, Code::InvalidRecord);
    }
}

#[test]
fn nobody_becomes_their_own_ancestor() {
    let family = Family::new();
    let line: Vec<_> = (0..6)
        .map(|index| family.person(&format!("Generation {index}")))
        .collect();
    let mut links = Vec::new();
    for pair in line.windows(2) {
        let kind = if links.len() % 2 == 0 {
            "biological"
        } else {
            "adoptive"
        };
        links.push(family.change(parent(&pair[0], &pair[1], kind)));
    }
    // Two lines to one ancestor are normal and are not a loop.
    family.change(parent(&line[0], &line[2], "biological"));
    for kind in ["biological", "adoptive"] {
        for older in 0..5 {
            assert_eq!(
                family.refused(parent(&line[5], &line[older], kind)).code,
                Code::InvalidRecord
            );
        }
    }
    let guardian = family.change(parent(&line[5], &line[0], "guardian"));
    // Editing the kind of a link is checked too.
    let mut edit = parent(&line[5], &line[0], "biological");
    edit["edit"] = json!({"id":guardian,"revision":1});
    assert_eq!(family.refused(edit).code, Code::InvalidRecord);

    // Archiving opens the line. The archived link can then no longer return.
    family.change(archive("parent_link", &links[2], 1, true));
    family.change(parent(&line[5], &line[0], "biological"));
    assert_eq!(
        family
            .refused(archive("parent_link", &links[2], 2, false))
            .code,
        Code::InvalidRecord
    );
}

#[test]
fn records_cannot_cross_into_another_dataset() {
    let family = Family::new();
    let other = family
        .with(|store| store.add_dataset("Other family"))
        .unwrap()
        .value;
    let here = family.person("Here");
    let there = family
        .with(|store| store.add_person(&other, "There"))
        .unwrap()
        .value;
    let source = family
        .try_in(
            &other,
            json!({"change":"source","title":"Other book","detail":""}),
        )
        .unwrap();
    let name = family.change(
        json!({"change":"name","person":here,"kind":"other","value":"H","certainty":"certain"}),
    );
    for refusal in [
        parent(&here, &there, "guardian"),
        couple(&here, &there, "marriage", Value::Null, Value::Null, "none"),
        merge(&there, &here),
        json!({"change":"citation","source":source,"record":"name","target":name,"detail":""}),
    ] {
        assert_eq!(family.refused(refusal.clone()).code, Code::InvalidRecord);
        assert!(family.try_in(&other, refusal).is_err());
    }
    let rename =
        json!({"change":"person","edit":{"id":here,"revision":1},"name":"Moved","biography":""});
    assert_eq!(
        family.try_in(&other, rename).unwrap_err().code,
        Code::RecordChanged
    );
    let found = family
        .with(|store| store.query(|db| profile(db, &other, &here)))
        .unwrap()
        .value;
    assert_eq!(found, None);
    // The database refuses a crossing even if the checks above were missing.
    let db = Connection::open(family.with(|store| store.path())).unwrap();
    configure(&db).unwrap();
    assert!(db
        .execute(
            "INSERT INTO parent_links(dataset_id,parent_id,child_id,kind,detail,certainty) VALUES(?1,?2,?3,'guardian','','certain')",
            [&family.dataset, &here, &there],
        )
        .is_err());
}

#[test]
fn a_merge_shows_one_person_and_undo_returns_both_with_later_edits() {
    let family = Family::new();
    let [kept, duplicate, child, partner] =
        ["Avery Example", "A. Example", "Child", "Partner"].map(|name| family.person(name));
    family.change(json!({"change":"person","edit":{"id":duplicate,"revision":1},"name":"A. Example","biography":"From the second book."}));
    let fact = family.change(json!({"change":"fact","person":duplicate,"kind":"birth","date":exact("1890"),"place":"","detail":"","certainty":"probable"}));
    let source = family.change(json!({"change":"source","title":"Second book","detail":""}));
    family.change(json!({"change":"citation","source":source,"record":"fact","target":fact,"detail":"Page 4"}));
    // Both people had the same child, each with separate evidence.
    family.change(parent(&kept, &child, "biological"));
    family.change(parent(&duplicate, &child, "biological"));
    family.change(couple(
        &duplicate,
        &partner,
        "marriage",
        Value::Null,
        Value::Null,
        "none",
    ));
    let before = family.dump();

    family.change(merge(&duplicate, &kept));
    assert_eq!(family.people(""), ["Avery Example", "Child", "Partner"]);
    // The other name still finds them, and either ID opens the one profile.
    assert_eq!(family.people("a. ex"), ["Avery Example"]);
    let profile = family.profile(&duplicate);
    assert_eq!(profile, family.profile(&kept));
    assert_eq!(profile.person.id, kept);
    assert_eq!(
        (
            profile.merged[0].name.as_str(),
            profile.merged[0].biography.as_str()
        ),
        ("A. Example", "From the second book.")
    );
    assert_eq!(
        (
            profile.facts[0].person.as_str(),
            profile.facts[0].citations[0].title.as_str()
        ),
        (duplicate.as_str(), "Second book")
    );
    assert_eq!(profile.children.len(), 2);
    assert_eq!(profile.partnerships[0].relative.name, "Partner");
    assert_eq!(family.profile(&partner).partnerships[0].relative.id, kept);

    // A second copy of a parent cannot be added through the merged person.
    assert_eq!(
        family.refused(parent(&kept, &child, "biological")).code,
        Code::InvalidRecord
    );
    for refusal in [
        merge(&duplicate, &partner),
        merge(&partner, &duplicate),
        parent(&duplicate, &partner, "step"),
        archive("person", &duplicate, 2, true),
        unmerge(&kept),
    ] {
        assert!(matches!(
            family.refused(refusal).code,
            Code::InvalidRecord | Code::RecordChanged
        ));
    }
    // An existing record of the merged person can still be corrected.
    family.change(json!({"change":"fact","edit":{"id":fact,"revision":1},"person":duplicate,"kind":"birth","date":exact("1891"),"place":"","detail":"","certainty":"certain"}));
    family.change(unmerge(&duplicate));
    assert_eq!(
        family.people(""),
        ["A. Example", "Avery Example", "Child", "Partner"]
    );
    assert_eq!(
        family.profile(&duplicate).facts[0]
            .date
            .as_ref()
            .unwrap()
            .to_string(),
        "1891"
    );
    assert!(family.profile(&kept).facts.is_empty());
    let after = family.dump();
    let changed: Vec<_> = after.iter().filter(|line| !before.contains(line)).collect();
    assert_eq!(
        (changed.len(), after.len()),
        (1, before.len()),
        "{changed:?}"
    );
    assert!(changed[0].starts_with("person_facts"));
    assert_eq!(
        family.refused(unmerge(&duplicate)).code,
        Code::RecordChanged
    );
}

#[test]
fn merges_that_contradict_the_tree_are_refused_and_undone_in_order() {
    let family = Family::new();
    let [grandparent, parent_, child, partner, one, two] =
        ["Grandparent", "Parent", "Child", "Partner", "One", "Two"].map(|name| family.person(name));
    family.change(parent(&grandparent, &parent_, "biological"));
    family.change(parent(&parent_, &child, "biological"));
    family.change(couple(
        &child,
        &partner,
        "marriage",
        Value::Null,
        Value::Null,
        "none",
    ));
    // A parent and child, a couple, and two ends of one line.
    for (person, into) in [
        (&child, &parent_),
        (&partner, &child),
        (&child, &grandparent),
        (&grandparent, &child),
    ] {
        assert_eq!(
            family.refused(merge(person, into)).code,
            Code::InvalidRecord
        );
    }
    assert_eq!(
        family.refused(merge(&child, &child)).code,
        Code::InvalidRecord
    );

    family.change(merge(&one, &two));
    family.change(merge(&two, &child));
    assert_eq!(family.profile(&one).person.id, child);
    assert_eq!(family.profile(&child).merged.len(), 2);
    // A loop is found through merged people as well.
    assert_eq!(
        family
            .refused(parent(&child, &grandparent, "adoptive"))
            .code,
        Code::InvalidRecord
    );
    assert_eq!(family.refused(unmerge(&one)).code, Code::InvalidRecord);
    family.change(unmerge(&two));
    assert_eq!(family.profile(&one).person.id, two);
    family.change(unmerge(&one));
    assert_eq!(family.people("").len(), 6);

    // An archived link can contradict a merge that was made in the meantime.
    let link = family.change(parent(&one, &two, "guardian"));
    family.change(archive("parent_link", &link, 1, true));
    family.change(merge(&one, &two));
    assert_eq!(
        family.refused(archive("parent_link", &link, 2, false)).code,
        Code::InvalidRecord
    );
}

#[test]
fn version_two_trees_gain_profiles_and_keep_their_people() {
    let family = Family::new();
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    std::fs::create_dir(&root).unwrap();
    let old = Connection::open(store.path()).unwrap();
    old.execute_batch(include_str!("schema.sql")).unwrap();
    old.execute_batch(ARCHIVE_PERSONS).unwrap();
    old.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    old.pragma_update(None, "user_version", 2).unwrap();
    old.execute_batch(
        "INSERT INTO family_owner VALUES(1,'one');
         INSERT INTO datasets VALUES('original','Original');
         INSERT INTO persons VALUES('original','kept-id','Avery',1);",
    )
    .unwrap();
    drop(old);
    let person = store
        .query(|db| profile(db, "original", "kept-id"))
        .unwrap()
        .value
        .unwrap()
        .person;
    assert_eq!(
        (person.name.as_str(), person.archived, person.revision),
        ("Avery", true, 1)
    );
    // An upgraded tree and a new one have the same structure.
    let structure = |db: &Connection| schema(db);
    assert_eq!(
        store.query(structure).unwrap().value,
        family.with(|store| store.query(structure)).unwrap().value
    );
}

#[test]
fn snapshots_carry_profiles_links_merges_and_evidence() {
    let family = Family::new();
    let [one, two, child] = ["One", "Two", "Child"].map(|name| family.person(name));
    let link = family.change(parent(&one, &child, "adoptive"));
    let source = family.change(json!({"change":"source","title":"Book","detail":""}));
    family.change(json!({"change":"citation","source":source,"record":"parent_link","target":link,"detail":""}));
    family.change(merge(&two, &one));
    let copy = family.fixture.0.join("copy.sqlite");
    family.with(|store| store.backup(&copy)).unwrap();

    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.restore(&copy, None).unwrap();
    assert_eq!(store.query(dump).unwrap().value, family.dump());
}

#[test]
fn a_change_issued_before_a_workspace_switch_saves_nothing() {
    let family = Family::new();
    let avery = family.person("Avery");
    let before = family.dump();
    super::tests::switch(&family.settings, "two");
    let edit =
        json!({"change":"person","edit":{"id":avery,"revision":1},"name":"Late","biography":""});
    assert_eq!(
        family.attempt(edit).unwrap_err().code,
        Code::WorkspaceChanged
    );
    super::tests::switch(&family.settings, "one");
    assert_eq!(family.dump(), before);
}

#[test]
fn long_lists_are_paged_and_large_families_stay_quick() {
    let family = Family::new();
    let mut db = Connection::open(family.with(|store| store.path())).unwrap();
    configure(&db).unwrap();
    let tx = db.transaction().unwrap();
    let count = 10_000;
    for index in 0..count {
        tx.execute(
            "INSERT INTO persons(dataset_id,id,display_name) VALUES(?1,?2,?3)",
            [
                &family.dataset,
                &format!("p{index}"),
                &format!("Person {index:05}"),
            ],
        )
        .unwrap();
        if index > 0 {
            tx.execute(
                "INSERT INTO parent_links(dataset_id,parent_id,child_id,kind,detail,certainty) VALUES(?1,?2,?3,'biological','','certain')",
                [&family.dataset, &format!("p{}", (index - 1) / 2), &format!("p{index}")],
            )
            .unwrap();
        }
    }
    tx.commit().unwrap();
    drop(db);
    let page = |offset| {
        family
            .with(|store| store.query(|db| people(db, &family.dataset, "", false, offset)))
            .unwrap()
            .value
    };
    let (first, last) = (page(0), page(9_900));
    assert_eq!(
        (first.total, first.people.len(), last.people.len()),
        (count, 200, 100)
    );
    assert_eq!(last.people[99].name, "Person 09999");
    let start = std::time::Instant::now();
    assert_eq!(
        family
            .attempt(parent("p9999", "p0", "biological"))
            .unwrap_err()
            .code,
        Code::InvalidRecord
    );
    let loop_check = start.elapsed();
    let start = std::time::Instant::now();
    assert_eq!(family.profile("p1").children.len(), 2);
    println!(
        "{count} people: refused loop in {loop_check:?}, profile in {:?}",
        start.elapsed()
    );
    // Far above the expected time. It only catches a check that grows out of hand.
    assert!(loop_check < Duration::from_secs(5));
}

/// The view checks its own types against the same file.
#[test]
fn the_view_and_native_code_agree_on_every_field() {
    let sample: Value =
        serde_json::from_str(include_str!("../../../src/familyTree/records.sample.json")).unwrap();
    let listed = |id: &str, name: &str| Listed {
        id: id.into(),
        name: name.into(),
    };
    let person = |id: &str, name: &str, biography: &str, revision| Person {
        id: id.into(),
        name: name.into(),
        biography: biography.into(),
        archived: false,
        revision,
    };
    let date = |qualifier, start: &str, end: Option<&str>| {
        Some(FamilyDate {
            qualifier,
            start: start.into(),
            end: end.map(Into::into),
        })
    };
    let profile = Profile {
        person: person("p1", "Avery", "Invented.", 2),
        merged: vec![person("p2", "A.", "", 1)],
        names: vec![Named {
            id: "n1".into(),
            person: "p1".into(),
            kind: NameKind::Birth,
            value: "Avery Early".into(),
            certainty: Certainty::Probable,
            archived: true,
            revision: 1,
            citations: vec![],
        }],
        facts: vec![Fact {
            id: "f1".into(),
            person: "p2".into(),
            kind: FactKind::Residence,
            date: date(Qualifier::Between, "1890", Some("1895-06")),
            place: "Harbor".into(),
            detail: String::new(),
            certainty: Certainty::Disputed,
            archived: false,
            revision: 1,
            citations: vec![Cited {
                id: "c1".into(),
                source: "s1".into(),
                title: "Book".into(),
                detail: "Page 4".into(),
                archived: false,
                revision: 1,
            }],
        }],
        parents: vec![ParentLink {
            id: "l1".into(),
            parent: "p3".into(),
            child: "p1".into(),
            relative: listed("p3", "Casey"),
            kind: ParentKind::Adoptive,
            started: date(Qualifier::About, "1892", None),
            ended: None,
            detail: String::new(),
            certainty: Certainty::Certain,
            archived: false,
            revision: 1,
            citations: vec![],
        }],
        children: vec![],
        partnerships: vec![Partnership {
            id: "m1".into(),
            people: ["p1".into(), "p4".into()],
            relative: listed("p4", "Drew"),
            kind: PartnerKind::Marriage,
            started: None,
            ended: None,
            ending: Ending::Divorce,
            detail: String::new(),
            certainty: Certainty::Unknown,
            archived: false,
            revision: 3,
            citations: vec![],
        }],
    };
    assert_eq!(serde_json::to_value(profile).unwrap(), sample["profile"]);
    for change in sample["changes"].as_array().unwrap() {
        serde_json::from_value::<Change>(change.clone()).unwrap();
    }
}

#[test]
fn the_tree_shows_current_people_and_each_link_once() {
    let family = Family::new();
    let [parent_, copy, child, partner, hidden] =
        ["Parent", "Copy", "Child", "Partner", "Hidden"].map(|name| family.person(name));
    let birth = |person: &str, date: Value, certainty: &str| json!({"change":"fact","person":person,"kind":"birth","date":date,"place":"","detail":"","certainty":certainty});
    family.change(birth(&parent_, exact("1880"), "disputed"));
    family.change(birth(&copy, exact("1881"), "certain"));
    family.change(birth(&child, Value::Null, "certain"));
    for person in [&parent_, &copy] {
        family.change(parent(person, &child, "biological"));
        family.change(couple(
            person,
            &partner,
            "marriage",
            Value::Null,
            Value::Null,
            "divorce",
        ));
    }
    family.change(parent(&parent_, &child, "guardian"));
    family.change(parent(&hidden, &child, "adoptive"));
    let removed = family.change(parent(&partner, &child, "step"));
    family.change(archive("parent_link", &removed, 1, true));
    family.change(archive("person", &hidden, 1, true));
    family.change(merge(&copy, &parent_));

    let graph = || {
        family
            .with(|store| store.query(|db| super::graph::graph(db, &family.dataset)))
            .unwrap()
            .value
    };
    let shown = graph();
    let mut names: Vec<_> = shown
        .people
        .iter()
        .map(|person| person.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Child", "Parent", "Partner"]);
    let born = |id: &str| {
        shown
            .people
            .iter()
            .find(|person| person.id == id)
            .unwrap()
            .born
            .as_ref()
            .map(ToString::to_string)
    };
    // The better supported date came from the merged person.
    assert_eq!(
        (born(&parent_).as_deref(), born(&child)),
        (Some("1881"), None)
    );
    let mut kinds: Vec<_> = shown
        .parents
        .iter()
        .map(|link| {
            assert_eq!((&link.parent, &link.child), (&parent_, &child));
            format!("{:?}", link.kind)
        })
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, ["Biological", "Guardian"]);
    let sure = |shown: &super::graph::Graph| {
        let mut links = shown.parents.iter();
        links
            .find(|link| link.kind == ParentKind::Biological)
            .unwrap()
            .certainty
    };
    assert_eq!(sure(&shown), Certainty::Certain);
    assert_eq!(shown.couples.len(), 1);
    assert!(shown.couples[0].ended);
    // Married again: the couple is current while one period has not ended.
    family.change(couple(
        &partner,
        &parent_,
        "marriage",
        Value::Null,
        Value::Null,
        "none",
    ));
    assert!(!graph().couples[0].ended);
}
