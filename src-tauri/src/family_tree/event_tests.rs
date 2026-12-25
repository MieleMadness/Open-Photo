use super::{
    events::{event, places, timeline, Event, Moment, Place, Places, Timeline},
    photo_tests::Album,
    photos::Owner,
    profile_tests::{archive, couple, dump, exact, merge, unmerge, Family},
    profiles::{EventKind, FactKind, PartnerKind},
    store::Store,
    store_tests::Fixture,
    *,
};
use serde_json::{json, Value};

fn story(title: &str, started: Value, people: &[&str]) -> Value {
    json!({"change":"event","kind":"story","title":title,"started":started,"ended":null,"place":"Harbor","detail":"Invented.","certainty":"probable","people":people})
}
fn participant(event: &str, revision: i64, person: &str, present: bool) -> Value {
    json!({"change":"participant","event":{"id":event,"revision":revision},"person":person,"present":present})
}
fn fact(person: &str, kind: &str, date: Value) -> Value {
    json!({"change":"fact","person":person,"kind":kind,"date":date,"place":"","detail":"","certainty":"certain"})
}

impl Family {
    fn event(&self, id: &str) -> Event {
        self.with(|store| store.query(|db| event(db, &self.dataset, id)))
            .unwrap()
            .value
            .unwrap()
    }
    fn page(&self, person: Option<&str>, archived: bool, offset: usize) -> Timeline {
        self.with(|store| store.query(|db| timeline(db, &self.dataset, person, archived, offset)))
            .unwrap()
            .value
    }
    fn titles(&self, person: Option<&str>) -> Vec<String> {
        let entries = self.page(person, false, 0).entries;
        entries.into_iter().map(|entry| entry.title).collect()
    }
}

#[test]
fn an_event_keeps_its_story_people_sources_and_photos() {
    let album = Album::new();
    let family = &album.family;
    let [avery, casey, blake] = ["Avery", "Casey", "Blake"].map(|name| family.person(name));
    let id = family.change(story(
        " The crossing ",
        json!({"qualifier":"between","start":"1921","end":"1922-03"}),
        &[&avery, &casey, &avery],
    ));
    let source = family.change(json!({"change":"source","title":"Letters","detail":""}));
    let cited = family.change(
        json!({"change":"citation","source":source,"record":"event","target":id,"detail":"Page 2"}),
    );
    let saved = family.event(&id);
    assert_eq!(
        (saved.title.as_str(), saved.kind, saved.revision),
        ("The crossing", EventKind::Story, 1)
    );
    let names = |event: &Event| {
        let people = event.people.iter();
        people.map(|one| one.shown.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&saved), ["Avery", "Casey"]);
    assert_eq!(saved.citations[0].detail, "Page 2");

    family.change(participant(&id, 1, &blake, true));
    assert_eq!(names(&family.event(&id)), ["Avery", "Blake", "Casey"]);
    family.change(participant(&id, 2, &casey, false));
    family.change(json!({"change":"event","edit":{"id":id,"revision":3},"kind":"travel","title":"The voyage","started":null,"ended":null,"place":"","detail":"","certainty":"certain"}));
    let edited = family.event(&id);
    assert_eq!((edited.kind, edited.revision), (EventKind::Travel, 4));
    assert_eq!(names(&edited), ["Avery", "Blake"]);
    family.change(archive("event_citation", &cited, 1, true));
    assert!(family.event(&id).citations[0].archived);

    let owner = Owner::Event(id.clone());
    let file = album.file("Pictures/ship.jpg", "ship");
    let link = album.try_link_to(&family.dataset, &owner, &file).unwrap();
    assert_eq!(album.page_of(&owner, false, 0).photos[0].owner, id);
    // A photo of an event is not automatically a photo of its participants.
    assert_eq!(album.page_of(&Owner::Person(avery), false, 0).total, 0);
    family.change(archive("event_photo", &link, 1, true));
    assert_eq!(album.page_of(&owner, true, 0).total, 1);
    family.change(archive("event", &id, 4, true));
    assert_eq!(
        album
            .try_link_to(&family.dataset, &owner, &file)
            .unwrap_err()
            .code,
        Code::InvalidRecord
    );
}

#[test]
fn unsafe_event_changes_save_nothing() {
    let family = Family::new();
    let [avery, casey, hidden] = ["Avery", "Casey", "Hidden"].map(|name| family.person(name));
    family.change(archive("person", &hidden, 1, true));
    let id = family.change(story("Fair", exact("1930"), &[&avery]));
    let other = family
        .with(|store| store.add_dataset("Other"))
        .unwrap()
        .value;
    let source = family.change(json!({"change":"source","title":"Letters","detail":""}));
    let foreign = family
        .try_in(
            &other,
            json!({"change":"source","title":"Foreign","detail":""}),
        )
        .unwrap();
    let mut reversed = story("Fair", exact("1930"), &[&avery]);
    reversed["ended"] = exact("1929");
    let mut edited = story("Fair", exact("1930"), &[&casey]);
    edited["edit"] = json!({"id":id,"revision":1});
    for change in [
        story("Fair", Value::Null, &[]),
        story("  ", Value::Null, &[&avery]),
        story("Fair", Value::Null, &[&avery, &hidden]),
        reversed,
        edited,
        participant(&id, 1, &avery, false),
        participant(&id, 1, &avery, true),
        participant(&id, 1, &hidden, true),
        participant(&id, 1, &casey, false),
        json!({"change":"citation","source":foreign,"record":"event","target":id,"detail":""}),
        json!({"change":"citation","source":source,"record":"event","target":"none","detail":""}),
    ] {
        assert_eq!(family.refused(change).code, Code::InvalidRecord);
    }
    assert_eq!(
        family.refused(participant(&id, 9, &casey, true)).code,
        Code::RecordChanged
    );
    // Neither the event nor a person can be reached from another family.
    let before = family.dump();
    for change in [
        story("Fair", Value::Null, &[&avery]),
        participant(&id, 1, &casey, true),
        archive("event", &id, 1, true),
    ] {
        assert!(family.try_in(&other, change).is_err());
    }
    assert_eq!(family.dump(), before);
}

#[test]
fn a_timeline_orders_everything_and_shows_merged_people_once() {
    let family = Family::new();
    let [avery, copy, casey, hidden] =
        ["Avery", "Copy", "Casey", "Hidden"].map(|name| family.person(name));
    family.change(fact(&copy, "birth", exact("1900-05")));
    family.change(fact(&casey, "residence", Value::Null));
    family.change(fact(&hidden, "birth", exact("1890")));
    family.change(couple(
        &avery,
        &casey,
        "marriage",
        exact("1925"),
        Value::Null,
        "none",
    ));
    let shared = family.change(story("Fair", exact("1930"), &[&avery, &copy, &hidden]));
    family.change(story("Undated", Value::Null, &[&casey]));
    family.change(archive("person", &hidden, 1, true));
    family.change(merge(&copy, &avery));

    let all = family.page(None, false, 0);
    let moments: Vec<_> = all.entries.iter().map(|entry| &entry.moment).collect();
    assert_eq!(all.total, 5);
    assert_eq!(
        moments[..3],
        [
            &Moment::Fact(FactKind::Birth),
            &Moment::Partnership(PartnerKind::Marriage),
            &Moment::Event(EventKind::Story)
        ]
    );
    let names = |index: usize| {
        let people = all.entries[index].people.iter();
        people
            .map(|person| person.name.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(0), ["Avery"]);
    assert_eq!(names(2), ["Avery", "Hidden"]);
    assert_eq!(family.page(Some(&copy), false, 0).total, 3);
    assert_eq!(family.page(Some(&hidden), false, 0).total, 2);
    family.change(unmerge(&copy));
    assert_eq!(family.page(Some(&copy), false, 0).total, 2);

    family.change(archive("event", &shared, 1, true));
    assert_eq!(family.titles(Some(&copy)), [""]);
    assert_eq!(family.page(None, true, 0).entries[0].title, "Fair");
}

#[test]
fn the_view_and_native_code_agree_on_events() {
    let sample: Value =
        serde_json::from_str(include_str!("../../../src/familyTree/records.sample.json")).unwrap();
    let family = Family::new();
    let avery = family.person("Avery");
    let id = family.change(story("Fair", exact("1930"), &[&avery]));
    let source = family.change(json!({"change":"source","title":"Book","detail":""}));
    family.change(
        json!({"change":"citation","source":source,"record":"event","target":id,"detail":""}),
    );
    family.change(fact(&avery, "birth", exact("1900")));
    fn keys(value: &Value) -> Value {
        match value {
            Value::Object(fields) => fields
                .iter()
                .map(|(name, value)| (name.clone(), keys(value)))
                .collect(),
            Value::Array(items) => items.iter().map(keys).collect(),
            _ => Value::Null,
        }
    }
    let event = serde_json::to_value(family.event(&id)).unwrap();
    assert_eq!(keys(&event), keys(&sample["event"]));
    let entries = serde_json::to_value(family.page(None, false, 0)).unwrap();
    assert_eq!(keys(&entries), keys(&sample["timeline"]));
}

#[test]
fn long_timelines_are_paged_quickly_and_snapshots_keep_events() {
    let family = Family::new();
    let avery = family.person("Avery");
    family.change(story("Fair", exact("1930"), &[&avery]));
    let mut db = Connection::open(family.with(|store| store.path())).unwrap();
    let tx = db.transaction().unwrap();
    for number in 0..10_000 {
        let id = format!("p{number}");
        tx.execute(
            "INSERT INTO persons(dataset_id,id,display_name) VALUES(?1,?2,?2)",
            [&family.dataset, &id],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO person_facts(dataset_id,person_id,kind,date,place,detail,certainty)
             VALUES(?1,?2,'birth',?3,'','','certain')",
            [&family.dataset, &id, &format!("{}", 1000 + number % 1000)],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    drop(db);
    let start = std::time::Instant::now();
    let first = family.page(None, false, 0);
    println!("10000 facts: timeline in {:?}", start.elapsed());
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!((first.total, first.entries.len()), (10_001, 200));
    assert_eq!(family.page(None, false, 10_000).entries.len(), 1);

    let copy = family.fixture.0.join("copy.sqlite");
    family.with(|store| store.backup(&copy)).unwrap();
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.restore(&copy, None).unwrap();
    assert_eq!(store.query(dump).unwrap().value, family.dump());
}

#[test]
fn version_four_trees_gain_events() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    std::fs::create_dir(&root).unwrap();
    let old = Connection::open(store.path()).unwrap();
    for step in [
        include_str!("schema.sql"),
        ARCHIVE_PERSONS,
        PROFILES,
        PHOTOS,
    ] {
        old.execute_batch(step).unwrap();
    }
    old.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    old.pragma_update(None, "user_version", 4).unwrap();
    old.execute_batch(
        "INSERT INTO family_owner VALUES(1,'one');
         INSERT INTO datasets VALUES('original','Original');
         INSERT INTO persons(dataset_id,id,display_name) VALUES('original','kept-id','Avery');",
    )
    .unwrap();
    drop(old);
    let change = serde_json::from_value(story("Fair", Value::Null, &["kept-id"])).unwrap();
    store.change("original", &change).unwrap();
    let fresh = Family::new();
    let structure = |db: &Connection| schema(db);
    assert_eq!(
        store.query(structure).unwrap().value,
        fresh.with(|store| store.query(structure)).unwrap().value
    );
}

#[test]
fn places_join_facts_and_events_without_guessing() {
    let family = Family::new();
    let [avery, copy, casey] = ["Avery", "A.", "Casey"].map(|name| family.person(name));
    let live = |person: &str, place: &str, date: Value| {
        let mut change = fact(person, "residence", date);
        change["place"] = place.into();
        family.change(change)
    };
    live(&avery, "Harbor", exact("1920"));
    live(&copy, "harbor ", exact("1891-02"));
    live(&casey, "Harbor, Example", Value::Null);
    let removed = live(&casey, "Hidden", Value::Null);
    family.change(archive("fact", &removed, 1, true));
    family.change(story("A story", Value::Null, &[&casey, &avery]));
    family.change(fact(&casey, "birth", exact("1900")));
    family.change(merge(&copy, &avery));
    let found = || {
        let reply = family.with(|store| store.query(|db| places(db, &family.dataset)));
        reply.unwrap().value
    };
    let found_places = found();
    assert_eq!(found_places.total, 2);
    let [harbor, other] = &found_places.places[..] else {
        panic!("{found_places:?}")
    };
    // The earliest record gives the spelling. The merged person counts once.
    assert_eq!((harbor.place.as_str(), harbor.records), ("harbor", 3));
    let names: Vec<_> = harbor.people.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Avery", "Casey"]);
    let text = |date: &Option<super::date::FamilyDate>| date.as_ref().map(ToString::to_string);
    assert_eq!(text(&harbor.first).as_deref(), Some("1891-02"));
    assert_eq!(text(&harbor.last).as_deref(), Some("1920"));
    assert_eq!(
        (other.place.as_str(), &other.first),
        ("Harbor, Example", &None)
    );

    let sample: Value =
        serde_json::from_str(include_str!("../../../src/familyTree/records.sample.json")).unwrap();
    let answer = Places {
        total: 1,
        places: vec![Place {
            place: "Harbor".into(),
            records: 2,
            people: vec![super::profiles::Listed {
                id: "p1".into(),
                name: "Avery".into(),
            }],
            first: serde_json::from_value(json!({"qualifier":"about","start":"1890"})).unwrap(),
            last: None,
        }],
    };
    assert_eq!(serde_json::to_value(answer).unwrap(), sample["places"]);
}
