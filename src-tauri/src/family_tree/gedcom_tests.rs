use super::{
    date::FamilyDate,
    gedcom::{decode, parse, read_date, write, write_date},
    gedcom_export::Exported,
    gedcom_import::{LeftOut, Preview},
    profile_tests::{couple, exact, merge, Family},
    profiles::{self, Certainty, ParentKind},
    *,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

/// Invented people, as another program might write them.
const OTHER: &str = "\u{feff}0 HEAD
1 SOUR Elsewhere
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
0 @I1@ INDI
1 NAME Avery /Example/
2 GIVN Avery
2 SURN Example
2 NICK Ave
1 SEX M
1 BIRT
2 DATE 12 MAR 1890
2 PLAC Harbor, Example
2 SOUR @S1@
3 PAGE Entry 4
3 QUAY 3
1 DEAT
2 DATE (in the hard winter)
2 CAUS An invented illness
1 EVEN Something
2 TYPE Medical
1 OCCU Boat builder
2 DATE FROM 1910 TO 1920
1 NOTE First line
2 CONT Second li
2 CONC ne with a@@b
1 _UID 12345
0 @I2@ INDI
1 NAME Casey /Sample/
1 FAMS @F1@
0 @I3@ INDI
1 NAME Blake /Example/
1 FAMC @F1@
2 PEDI adopted
0 @I4@ INDI
1 NAME Drew /Example/
1 FAMC @F1@
2 PEDI sealing
0 @I5@ INDI
1 BIRT
2 DATE 30 FEB 1920
0 @F1@ FAM
1 HUSB @I1@
1 WIFE @I2@
1 CHIL @I3@
1 CHIL @I4@
1 CHIL @I5@
1 CHIL @I9@
1 MARR
2 DATE BET 1911 AND MAR 1912
2 PLAC Hillside
1 DIV
2 DATE ABT 1930
0 @S1@ SOUR
1 TITL Harbor register
1 AUTH A clerk
0 TRLR
";

impl Family {
    fn file(&self, name: &str, text: impl AsRef<[u8]>) -> PathBuf {
        let path = self.fixture.0.join(name);
        fs::write(&path, text).unwrap();
        path
    }
    fn preview(&self, path: &Path) -> Result<Preview, Error> {
        self.with(|store| store.preview_gedcom(path))
            .map(|reply| reply.value)
    }
    fn import(&self, path: &Path) -> Result<String, Error> {
        let fingerprint = self.preview(path)?.fingerprint;
        self.with(|store| store.import_gedcom(path, &fingerprint, "Imported"))
            .map(|reply| reply.value)
    }
    fn export(&self, dataset: &str, name: &str, withhold: bool) -> (String, Exported) {
        let path = self.fixture.0.join(name);
        let exported = self
            .with(|store| store.export_gedcom(dataset, &path, withhold))
            .unwrap();
        (fs::read_to_string(path).unwrap(), exported.value)
    }
    fn named(&self, dataset: &str, name: &str) -> profiles::Profile {
        self.with(|store| {
            store.query(|db| {
                let found = profiles::people(db, dataset, name, false, 0)?.people;
                profiles::profile(db, dataset, &found[0].id)
            })
        })
        .unwrap()
        .value
        .unwrap()
    }
}

fn out(item: &str, count: usize) -> LeftOut {
    LeftOut {
        item: item.into(),
        count,
    }
}

#[test]
fn a_file_from_another_program_is_previewed_then_saved_as_its_own_family() {
    let family = Family::new();
    family.person("Already here");
    let path = family.file("other.ged", OTHER);
    let before = family.dump();
    let preview = family.preview(&path).unwrap();
    assert_eq!(family.dump(), before, "looking saves nothing");
    assert_eq!(
        (
            preview.people,
            preview.couples,
            preview.parents,
            preview.facts
        ),
        (5, 1, 4, 4)
    );
    // Only the fifth person's link does not say how they are related.
    assert_eq!((preview.assumed, preview.private), (2, 2));
    assert_eq!(
        preview.left_out,
        [
            out("INDI.SEX", 1),
            out("INDI._UID", 1),
            out("Parent links marked as wrong or unsupported", 1),
            out("People who are missing from the file", 1),
            out("SOUR.QUAY", 1),
        ]
    );

    let dataset = family.import(&path).unwrap();
    assert_ne!(dataset, family.dataset);
    let avery = family.named(&dataset, "Avery");
    assert_eq!(avery.person.name, "Avery Example");
    assert_eq!(avery.person.biography, "First line\nSecond line with a@b");
    assert_eq!(avery.names[0].value, "Ave");
    // Dated facts come first.
    let [birth, work, death] = &avery.facts[..] else {
        panic!("{:?}", avery.facts)
    };
    assert_eq!(birth.date.as_ref().unwrap().to_string(), "1890-03-12");
    assert_eq!(
        (birth.place.as_str(), birth.certainty),
        ("Harbor, Example", Certainty::Unknown)
    );
    assert_eq!(birth.citations[0].title, "Harbor register");
    assert_eq!(birth.citations[0].detail, "Entry 4");
    // A date this app cannot hold keeps its words, and a period is not called exact.
    assert_eq!(
        (&death.date, death.detail.as_str()),
        (&None, "Date in file: (in the hard winter)")
    );
    assert_eq!(
        work.date.as_ref().unwrap().to_string(),
        "between 1910 and 1920"
    );
    assert_eq!(work.detail, "Boat builder\nDate in file: FROM 1910 TO 1920");
    let marriage = &avery.partnerships[0];
    assert_eq!(
        marriage.started.as_ref().unwrap().to_string(),
        "between 1911 and 1912-03"
    );
    assert_eq!(marriage.ended.as_ref().unwrap().to_string(), "about 1930");
    assert_eq!(marriage.detail, "Place: Hillside");
    let parents = |name| {
        let links = family.named(&dataset, name).parents;
        links
            .iter()
            .map(|link| (link.kind, link.certainty))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        parents("Blake"),
        [(ParentKind::Adoptive, Certainty::Unknown); 2]
    );
    assert_eq!(parents("Drew"), []);
    let unnamed = family.named(&dataset, "Name not recorded");
    assert_eq!(unnamed.facts[0].detail, "Date in file: 30 FEB 1920");
    assert_eq!(unnamed.parents.len(), 2);
    let all = family.dump().concat();
    assert!(!all.contains("illness") && !all.contains("Medical"));
    // The same file again is another family. The first one is not touched.
    assert_ne!(family.import(&path).unwrap(), dataset);
}

#[test]
fn unusable_changed_or_contradictory_files_save_nothing() {
    let family = Family::new();
    let before = family.dump();
    let person = |id: &str, more: &str| format!("0 @{id}@ INDI\n1 NAME {id}\n{more}");
    let whole = |body: &str| format!("0 HEAD\n{body}0 TRLR\n");
    let refused = |bytes: &[u8]| {
        let path = family.file("bad.ged", bytes);
        let error = family.import(&path).unwrap_err();
        assert_eq!(family.dump(), before);
        fs::remove_file(path).unwrap();
        error.code
    };
    let good = whole(&person("I1", ""));
    let cut = &good[..good.len() - 7];
    let mut latin = good.clone().into_bytes();
    latin.insert(20, 0xe9);
    for bytes in [
        b"".as_slice(),
        b"Not a family",
        cut.as_bytes(),
        &latin,
        whole("2 NAME Skipped a level\n").as_bytes(),
        whole("").as_bytes(),
        whole(&(person("I1", "1 FAMC @F1@\n") + "0 @F1@ FAM\n1 HUSB @I1@\n")).as_bytes(),
        // Each is a parent of the other.
        whole(
            &(person("I1", "")
                + &person("I2", "")
                + "0 @F1@ FAM\n1 HUSB @I1@\n1 CHIL @I2@\n0 @F2@ FAM\n1 HUSB @I2@\n1 CHIL @I1@\n"),
        )
        .as_bytes(),
    ] {
        assert_eq!(refused(bytes), Code::InvalidRecord);
    }
    assert!(family
        .preview(&family.fixture.0.join("missing.ged"))
        .is_err());

    let path = family.file("good.ged", &good);
    let seen = family.preview(&path).unwrap().fingerprint;
    fs::write(&path, good.replace("NAME I1", "NAME Other")).unwrap();
    let import = |name: &str, seen: &str| {
        family.with(|store| store.import_gedcom(&path, seen, name).map(|id| id.value))
    };
    assert_eq!(
        import("Changed", &seen).unwrap_err().code,
        Code::RecordChanged
    );
    let seen = family.preview(&path).unwrap().fingerprint;
    assert_eq!(import(" ", &seen).unwrap_err().code, Code::InvalidRecord);
    assert_eq!(family.dump(), before);
    import("Fine", &seen).unwrap();
}

/// A family that uses everything an export can hold.
fn full() -> (Family, [String; 5]) {
    let family = Family::new();
    let ids = ["Avery Example", "Casey", "Blake", "Drew", "Eli"].map(|name| family.person(name));
    let [avery, casey, blake, drew, eli] = &ids;
    let long = format!(
        "{}\n\n  @home@ {}",
        "word ".repeat(200).trim(),
        "é@".repeat(300)
    );
    family.change(json!({"change":"person","edit":{"id":avery,"revision":1},"name":"Avery Example","biography":long}));
    let source =
        family.change(json!({"change":"source","title":"Harbor register","detail":"Shelf 4"}));
    let cite = |record: &str, target: &str, detail: &str| {
        family.change(json!({"change":"citation","source":source,"record":record,"target":target,"detail":detail}));
    };
    let name = family.change(json!({"change":"name","person":avery,"kind":"married","value":"Avery Sample","certainty":"probable"}));
    cite("name", &name, "Page 2");
    let fact = |person: &str, kind: &str, date: Value, place: &str, detail: &str| {
        family.change(json!({"change":"fact","person":person,"kind":kind,"date":date,"place":place,"detail":detail,"certainty":"uncertain"}))
    };
    cite(
        "fact",
        &fact(avery, "birth", exact("1890-03-02"), "Harbor", "At home"),
        "Two\nlines",
    );
    fact(
        avery,
        "death",
        json!({"qualifier":"before","start":"1960-05"}),
        "",
        "",
    );
    fact(casey, "burial", Value::Null, "", "");
    fact(
        casey,
        "occupation",
        json!({"qualifier":"about","start":"1920"}),
        "Hillside",
        "Baker",
    );
    fact(
        casey,
        "migration",
        json!({"qualifier":"between","start":"1921","end":"1922-03"}),
        "",
        "By ship",
    );
    fact(casey, "other", Value::Null, "", "Kept bees");
    fact(
        blake,
        "residence",
        json!({"qualifier":"after","start":"0987"}),
        "Harbor",
        "",
    );
    let first = family.change(couple(
        avery,
        casey,
        "marriage",
        exact("1911"),
        exact("1920"),
        "divorce",
    ));
    cite("partnership", &first, "");
    family.change(couple(
        avery,
        casey,
        "marriage",
        exact("1925"),
        Value::Null,
        "none",
    ));
    family.change(couple(
        casey,
        drew,
        "partnership",
        exact("1930"),
        exact("1931"),
        "separation",
    ));
    let link = |parent: &str, child: &str, kind: &str, from: Value, detail: &str, sure: &str| {
        family.change(json!({"change":"parent_link","parent":parent,"child":child,"kind":kind,"started":from,"ended":null,"detail":detail,"certainty":sure}))
    };
    cite(
        "parent_link",
        &link(avery, blake, "biological", Value::Null, "", "certain"),
        "Entry 9",
    );
    link(
        casey,
        blake,
        "biological",
        Value::Null,
        "Said by a cousin",
        "probable",
    );
    link(drew, blake, "step", exact("1930"), "", "certain");
    link(drew, eli, "adoptive", exact("1935"), "", "disputed");
    link(
        casey,
        eli,
        "guardian",
        exact("1931"),
        "First time",
        "certain",
    );
    link(
        casey,
        eli,
        "guardian",
        exact("1940"),
        "Second time",
        "certain",
    );
    let event = family.change(json!({"change":"event","kind":"travel","title":"The crossing","started":exact("1921"),"ended":exact("1922"),"place":"Sea","detail":"A long story.\nWith two parts.","certainty":"certain","people":[avery,casey]}));
    cite("event", &event, "Letter");
    (family, ids)
}

#[test]
fn an_export_reads_back_as_the_same_family() {
    let (family, _) = full();
    let (text, exported) = family.export(&family.dataset, "first.ged", false);
    assert_eq!(
        (
            exported.people,
            exported.events,
            exported.sources,
            exported.withheld
        ),
        (5, 1, 1, 0)
    );
    assert_eq!(exported.left_out, []);
    for expected in [
        "1 NAME Avery Example\r\n",
        "2 DATE 2 MAR 1890\r\n",
        "2 DATE BET 1921 AND MAR 1922\r\n",
        "2 PEDI adopted\r\n",
        "2 RELA Step-parent\r\n",
        "2 STAT challenged\r\n",
    ] {
        assert!(text.contains(expected), "{expected}");
    }
    assert!(text.lines().all(|line| line.chars().count() <= 255));
    // Neither stored IDs nor local paths belong in the file.
    let path = family.fixture.0.join("first.ged");
    assert!(!text.contains(&family.dataset) && !text.contains("Temp"));

    let preview = family.preview(&path).unwrap();
    assert_eq!((preview.assumed, preview.private), (0, 0));
    assert_eq!(preview.left_out, []);
    let copy = family.import(&path).unwrap();
    assert_eq!(family.export(&copy, "second.ged", false).0, text);

    let kept = fs::read(&path).unwrap();
    let error = family
        .with(|store| store.export_gedcom(&copy, &path, false))
        .unwrap_err();
    assert_eq!(error.code, Code::DestinationUnavailable);
    assert_eq!(fs::read(&path).unwrap(), kept);
}

#[test]
fn an_export_can_withhold_everyone_who_may_be_living() {
    let (family, _) = full();
    let (text, exported) = family.export(&family.dataset, "safe.ged", true);
    // Avery has a death and Casey a burial.
    assert_eq!((exported.people, exported.withheld), (5, 3));
    assert_eq!(text.matches("NAME Living person").count(), 3);
    for secret in [
        "Blake",
        "Drew",
        "Eli",
        "1930",
        "1935",
        "Second time",
        "Entry 9",
        "cousin",
    ] {
        assert!(!text.contains(secret), "{secret}");
    }
    assert!(text.contains("The crossing"));
    parse(&text).unwrap();

    let event = json!({"change":"event","kind":"story","title":"A picnic","started":null,"ended":null,"place":"","detail":"","certainty":"certain","people":[
        family.named(&family.dataset, "Avery").person.id, family.named(&family.dataset, "Blake").person.id]});
    family.change(event);
    let (text, exported) = family.export(&family.dataset, "safer.ged", true);
    assert!(!text.contains("picnic"));
    assert_eq!(
        exported.left_out,
        [out("Events that include someone who may be living", 1)]
    );
}

#[test]
fn merged_people_are_written_once() {
    let family = Family::new();
    let [kept, other, child] = ["Avery", "A. Example", "Casey"].map(|name| family.person(name));
    for parent in [&kept, &other] {
        family.change(json!({"change":"parent_link","parent":parent,"child":child,"kind":"biological","detail":"","certainty":"certain"}));
    }
    family.change(merge(&other, &kept));
    let (text, exported) = family.export(&family.dataset, "merged.ged", false);
    assert_eq!((exported.people, exported.families), (2, 1));
    assert_eq!(
        exported.left_out,
        [out("Repeated parent links of merged people", 1)]
    );
    assert!(text.contains("1 NAME A. Example\r\n2 TYPE aka\r\n"));
    assert_eq!(text.matches("1 CHIL").count(), 1);
}

#[test]
fn long_text_and_every_kind_of_date_survive() {
    let value = format!("{}\n\n @I1@ {}", "a b".repeat(400), "@".repeat(500));
    let mut text = "0 HEAD\r\n".to_owned();
    write(&mut text, 1, "NOTE", &value);
    text.push_str("0 TRLR\r\n");
    assert!(text.lines().all(|line| line.len() <= 255));
    let wide: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    assert_eq!(decode(&wide).unwrap(), text);
    let records = parse(&text).unwrap();
    assert_eq!(records[0].children[0].text(), value);
    for (stored, written) in [
        ("1890", "1890"),
        ("about 0987", "ABT 0987"),
        ("before 1890-05", "BEF MAY 1890"),
        ("after 1890-05-02", "AFT 2 MAY 1890"),
        ("between 1890 and 1891-01", "BET 1890 AND JAN 1891"),
    ] {
        let (date, exact) = read_date(written);
        assert_eq!(
            (date.as_ref().unwrap().to_string().as_str(), exact),
            (stored, true)
        );
        assert_eq!(write_date(&date.unwrap()), written);
    }
    // Nothing is guessed from another calendar, a double year or a phrase.
    for text in [
        "@#DJULIAN@ 4 JAN 1700",
        "11 FEB 1731/32",
        "100 B.C.",
        "(spring)",
        "1 JAN",
        "BET 1900 AND 1890",
    ] {
        assert_eq!(read_date(text), (None, false), "{text}");
    }
    let (date, exact): (Option<FamilyDate>, bool) = read_date("EST 1900");
    assert_eq!(
        (date.unwrap().to_string().as_str(), exact),
        ("about 1900", false)
    );
}

#[test]
fn a_large_file_is_imported_and_exported_quickly() {
    let family = Family::new();
    let mut text = "0 HEAD\n".to_owned();
    const PEOPLE: usize = 10_000;
    for one in 1..=PEOPLE {
        text += &format!(
            "0 @I{one}@ INDI\n1 NAME Person {one}\n1 BIRT\n2 DATE {}\n2 SOUR Written here {one}\n",
            1000 + one / 20
        );
    }
    for one in 1..PEOPLE / 2 {
        text += &format!(
            "0 @F{one}@ FAM\n1 HUSB @I{one}@\n1 CHIL @I{}@\n1 CHIL @I{}@\n",
            one * 2,
            one * 2 + 1
        );
    }
    text += "0 TRLR\n";
    let path = family.file("large.ged", &text);
    let start = Instant::now();
    let dataset = family.import(&path).unwrap();
    let imported = start.elapsed();
    let (_, exported) = family.export(&dataset, "large-out.ged", false);
    println!(
        "{PEOPLE} people: import {imported:?}, export {:?}",
        start.elapsed() - imported
    );
    assert_eq!((exported.people, exported.sources), (PEOPLE, PEOPLE));
    assert!(start.elapsed() < Duration::from_secs(30));
}

#[test]
fn the_view_and_native_code_agree_on_files() {
    let sample: Value =
        serde_json::from_str(include_str!("../../../src/familyTree/records.sample.json")).unwrap();
    let preview = Preview {
        fingerprint: "f1".into(),
        people: 5,
        couples: 1,
        parents: 4,
        facts: 4,
        events: 0,
        sources: 1,
        assumed: 2,
        private: 2,
        left_out: vec![out("INDI.SEX", 1)],
    };
    let exported = Exported {
        people: 5,
        families: 3,
        events: 1,
        sources: 1,
        withheld: 2,
        left_out: vec![out("Links to photos and videos", 3)],
    };
    assert_eq!(
        serde_json::to_value(preview).unwrap(),
        sample["gedcom_preview"]
    );
    assert_eq!(
        serde_json::to_value(exported).unwrap(),
        sample["gedcom_export"]
    );
}
