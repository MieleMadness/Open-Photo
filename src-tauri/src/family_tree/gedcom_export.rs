//! Writes one family as GEDCOM 5.5.1.
//!
//! Merged people are written once. What the standard cannot say goes into tags that
//! start with `_`, which other programs may ignore. Nothing is written about photos,
//! removed records or this computer.
use super::{
    date::FamilyDate,
    gedcom::{parse, word, write, write_date},
    gedcom_import::LeftOut,
    profiles::{Certainty, Ending, EventKind, FactKind, Merges, NameKind, ParentKind, PartnerKind},
    Code, Error, WorkspaceScope,
};
use crate::safe_output::StagedOutput;
use rusqlite::{Connection, Row};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::Write,
    path::Path,
};

const PLACE: Error = Error::new(
    Code::DestinationUnavailable,
    "The GEDCOM file could not be saved there. Choose a new filename in an existing folder.",
);
const NOBODY: Error = Error::new(Code::InvalidRecord, "This family has nobody to export.");

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Exported {
    pub(super) people: usize,
    pub(super) families: usize,
    pub(super) events: usize,
    pub(super) sources: usize,
    /// People written without their name or any details.
    pub(super) withheld: usize,
    pub(super) left_out: Vec<LeftOut>,
}

struct Cite {
    source: String,
    detail: String,
}
struct Person {
    name: String,
    biography: String,
    archived: bool,
}
struct Name {
    kind: NameKind,
    value: String,
    certainty: Certainty,
    cites: Vec<Cite>,
}
struct Fact {
    kind: FactKind,
    date: Option<FamilyDate>,
    place: String,
    detail: String,
    certainty: Certainty,
    cites: Vec<Cite>,
}
struct Link {
    parent: String,
    child: String,
    kind: ParentKind,
    started: Option<FamilyDate>,
    ended: Option<FamilyDate>,
    detail: String,
    certainty: Certainty,
    cites: Vec<Cite>,
}
struct Couple {
    people: [String; 2],
    kind: PartnerKind,
    started: Option<FamilyDate>,
    ended: Option<FamilyDate>,
    ending: Ending,
    detail: String,
    certainty: Certainty,
    cites: Vec<Cite>,
}
struct Event {
    kind: EventKind,
    title: String,
    started: Option<FamilyDate>,
    ended: Option<FamilyDate>,
    place: String,
    detail: String,
    certainty: Certainty,
    people: Vec<String>,
    cites: Vec<Cite>,
}
/// One GEDCOM family: a couple or a single parent, with the children they share.
struct Family<'a> {
    partners: Vec<&'a str>,
    couples: Vec<&'a Couple>,
    children: BTreeMap<&'a str, (ParentKind, Vec<&'a Link>)>,
}

/// Everything current in one family, with merged people already joined.
pub(super) struct Tree {
    people: BTreeMap<String, Person>,
    /// Who was merged into each shown person.
    merged: HashMap<String, Vec<Person>>,
    names: HashMap<String, Vec<Name>>,
    facts: HashMap<String, Vec<Fact>>,
    links: Vec<Link>,
    couples: Vec<Couple>,
    events: Vec<Event>,
    sources: Vec<(String, String, String)>,
    photos: usize,
}

fn rows<T>(
    db: &Connection,
    dataset: &str,
    sql: &str,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> rusqlite::Result<Vec<T>> {
    db.prepare(sql)?.query_map([dataset], read)?.collect()
}

fn cites(
    db: &Connection,
    dataset: &str,
    table: &str,
    column: &str,
) -> rusqlite::Result<HashMap<String, Vec<Cite>>> {
    let sql = format!(
        "SELECT c.{column},c.source_id,c.detail FROM main.{table} c JOIN main.sources s
           ON s.dataset_id=c.dataset_id AND s.id=c.source_id
         WHERE c.dataset_id=?1 AND c.{column} IS NOT NULL AND c.archived=0 AND s.archived=0
         ORDER BY c.rowid"
    );
    let mut found = HashMap::<String, Vec<Cite>>::new();
    for (target, cite) in rows(db, dataset, &sql, |row| {
        Ok((
            row.get::<_, String>(0)?,
            Cite {
                source: row.get(1)?,
                detail: row.get(2)?,
            },
        ))
    })? {
        found.entry(target).or_default().push(cite);
    }
    Ok(found)
}

impl Tree {
    pub(super) fn load(db: &Connection, dataset: &str) -> rusqlite::Result<Self> {
        let merges = Merges::load(db, dataset)?;
        // Numbers in the order of entry replace stored IDs, so a file is repeatable
        // and says nothing about the database.
        let order: HashMap<String, String> = rows(
            db,
            dataset,
            "SELECT id FROM main.persons WHERE dataset_id=?1 ORDER BY rowid",
            |row| row.get::<_, String>(0),
        )?
        .into_iter()
        .enumerate()
        .map(|(index, id)| (id, format!("{index:08}")))
        .collect();
        let shown = |id: String| order.get(merges.shown(&id)).cloned().unwrap_or_default();
        let mut people = BTreeMap::new();
        let mut merged = HashMap::<String, Vec<Person>>::new();
        for (id, person) in rows(
            db,
            dataset,
            "SELECT id,display_name,biography,archived FROM main.persons WHERE dataset_id=?1 ORDER BY rowid",
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    Person {
                        name: row.get(1)?,
                        biography: row.get(2)?,
                        archived: row.get(3)?,
                    },
                ))
            },
        )? {
            let own = shown(id.clone());
            if merges.shown(&id) == id {
                people.insert(own, person);
            } else {
                merged.entry(own).or_default().push(person);
            }
        }
        people.retain(|_, person| !person.archived);

        let mut cited = cites(db, dataset, "citations", "name_id")?;
        let mut names = HashMap::<String, Vec<Name>>::new();
        for (person, name) in rows(
            db,
            dataset,
            "SELECT person_id,id,kind,value,certainty FROM main.person_names
             WHERE dataset_id=?1 AND archived=0 ORDER BY rowid",
            |row| {
                Ok((
                    shown(row.get(0)?),
                    Name {
                        cites: cited.remove(&row.get::<_, String>(1)?).unwrap_or_default(),
                        kind: row.get(2)?,
                        value: row.get(3)?,
                        certainty: row.get(4)?,
                    },
                ))
            },
        )? {
            names.entry(person).or_default().push(name);
        }

        let mut cited = cites(db, dataset, "citations", "fact_id")?;
        let mut facts = HashMap::<String, Vec<Fact>>::new();
        for (person, fact) in rows(
            db,
            dataset,
            "SELECT person_id,id,kind,date,place,detail,certainty FROM main.person_facts
             WHERE dataset_id=?1 AND archived=0 ORDER BY rowid",
            |row| {
                Ok((
                    shown(row.get(0)?),
                    Fact {
                        cites: cited.remove(&row.get::<_, String>(1)?).unwrap_or_default(),
                        kind: row.get(2)?,
                        date: row.get(3)?,
                        place: row.get(4)?,
                        detail: row.get(5)?,
                        certainty: row.get(6)?,
                    },
                ))
            },
        )? {
            facts.entry(person).or_default().push(fact);
        }

        let mut cited = cites(db, dataset, "citations", "parent_link_id")?;
        let mut links = rows(
            db,
            dataset,
            "SELECT id,parent_id,child_id,kind,started,ended,detail,certainty FROM main.parent_links
             WHERE dataset_id=?1 AND archived=0 ORDER BY rowid",
            |row| {
                Ok(Link {
                    cites: cited.remove(&row.get::<_, String>(0)?).unwrap_or_default(),
                    parent: shown(row.get(1)?),
                    child: shown(row.get(2)?),
                    kind: row.get(3)?,
                    started: row.get(4)?,
                    ended: row.get(5)?,
                    detail: row.get(6)?,
                    certainty: row.get(7)?,
                })
            },
        )?;
        links.retain(|link| people.contains_key(&link.parent) && people.contains_key(&link.child));

        let mut cited = cites(db, dataset, "citations", "partnership_id")?;
        let mut couples = rows(
            db,
            dataset,
            "SELECT id,first_id,second_id,kind,started,ended,ending,detail,certainty
             FROM main.partnerships WHERE dataset_id=?1 AND archived=0
             ORDER BY started IS NULL,rowid",
            |row| {
                Ok(Couple {
                    cites: cited.remove(&row.get::<_, String>(0)?).unwrap_or_default(),
                    people: [shown(row.get(1)?), shown(row.get(2)?)],
                    kind: row.get(3)?,
                    started: row.get(4)?,
                    ended: row.get(5)?,
                    ending: row.get(6)?,
                    detail: row.get(7)?,
                    certainty: row.get(8)?,
                })
            },
        )?;
        couples.retain(|couple| couple.people.iter().all(|one| people.contains_key(one)));

        let mut taking = HashMap::<String, Vec<String>>::new();
        for (event, person) in rows(
            db,
            dataset,
            "SELECT event_id,person_id FROM main.event_people WHERE dataset_id=?1",
            |row| Ok((row.get::<_, String>(0)?, shown(row.get(1)?))),
        )? {
            let all = taking.entry(event).or_default();
            if people.contains_key(&person) && !all.contains(&person) {
                all.push(person);
            }
        }
        let mut cited = cites(db, dataset, "event_citations", "event_id")?;
        let mut events = rows(
            db,
            dataset,
            "SELECT id,kind,title,started,ended,place,detail,certainty FROM main.events
             WHERE dataset_id=?1 AND archived=0 ORDER BY rowid",
            |row| {
                let id: String = row.get(0)?;
                Ok(Event {
                    people: taking.remove(&id).unwrap_or_default(),
                    cites: cited.remove(&id).unwrap_or_default(),
                    kind: row.get(1)?,
                    title: row.get(2)?,
                    started: row.get(3)?,
                    ended: row.get(4)?,
                    place: row.get(5)?,
                    detail: row.get(6)?,
                    certainty: row.get(7)?,
                })
            },
        )?;
        events.retain(|event| !event.people.is_empty());

        let sources = rows(
            db,
            dataset,
            "SELECT id,title,detail FROM main.sources WHERE dataset_id=?1 AND archived=0 ORDER BY rowid",
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let photos = db.query_row(
            "SELECT (SELECT count(*) FROM main.photo_links WHERE dataset_id=?1 AND archived=0)
                  + (SELECT count(*) FROM main.event_photos WHERE dataset_id=?1 AND archived=0)",
            [dataset],
            |row| row.get(0),
        )?;
        Ok(Self {
            people,
            merged,
            names,
            facts,
            links,
            couples,
            events,
            sources,
            photos,
        })
    }

    /// `withhold` hides everyone without a recorded death or burial.
    pub(super) fn text(&self, withhold: bool) -> Result<(String, Exported), Error> {
        if self.people.is_empty() {
            return Err(NOBODY);
        }
        let mut left = BTreeMap::<&str, usize>::new();
        let mut leave = |item, count| {
            if count > 0 {
                *left.entry(item).or_default() += count;
            }
        };
        leave("Links to photos and videos", self.photos);
        let gone = |id: &String| {
            let facts = self.facts.get(id).into_iter().flatten();
            let mut kinds = facts.map(|fact| fact.kind);
            kinds.any(|kind| matches!(kind, FactKind::Death | FactKind::Burial))
        };
        let hidden: HashSet<&str> = self
            .people
            .keys()
            .filter(|id| withhold && !gone(id))
            .map(String::as_str)
            .collect();
        let is_hidden = |id: &str| hidden.contains(id);
        let number: HashMap<&str, usize> = self
            .people
            .keys()
            .enumerate()
            .map(|(index, id)| (id.as_str(), index + 1))
            .collect();
        let events: Vec<&Event> = self
            .events
            .iter()
            .filter(|event| !event.people.iter().any(|one| is_hidden(one)))
            .collect();
        leave(
            "Events that include someone who may be living",
            self.events.len() - events.len(),
        );

        let (families, repeated) = self.families();
        leave("Repeated parent links of merged people", repeated);
        let mut own = HashMap::<&str, Vec<usize>>::new();
        let mut from = HashMap::<&str, Vec<usize>>::new();
        for (index, family) in families.iter().enumerate() {
            for partner in &family.partners {
                own.entry(*partner).or_default().push(index);
            }
            for child in family.children.keys() {
                from.entry(*child).or_default().push(index);
            }
        }
        let mut taking = HashMap::<&str, Vec<usize>>::new();
        for (index, event) in events.iter().enumerate() {
            for person in &event.people {
                taking.entry(person).or_default().push(index);
            }
        }
        let mut steps = HashMap::<&str, Vec<&Link>>::new();
        for link in self
            .links
            .iter()
            .filter(|link| link.kind == ParentKind::Step)
        {
            steps.entry(&link.child).or_default().push(link);
        }

        let mut page = Page {
            out: String::new(),
            sources: self
                .sources
                .iter()
                .enumerate()
                .map(|(index, (id, ..))| (id.as_str(), index + 1))
                .collect(),
            used: HashSet::new(),
        };
        page.line(0, "HEAD", "");
        page.line(1, "SOUR", "Open-Photo");
        page.raw(1, "SUBM", "@U1@");
        page.line(1, "GEDC", "");
        page.line(2, "VERS", "5.5.1");
        page.line(2, "FORM", "LINEAGE-LINKED");
        page.line(1, "CHAR", "UTF-8");
        page.raw(0, "@U1@", "SUBM");
        page.line(1, "NAME", "Open-Photo");
        for (id, person) in &self.people {
            let id = id.as_str();
            page.raw(0, &format!("@I{}@", number[id]), "INDI");
            if is_hidden(id) {
                page.line(1, "NAME", "Living person");
            } else {
                self.person(&mut page, id, person);
                for index in taking.get(id).into_iter().flatten() {
                    page.event(index + 1, events[*index]);
                }
            }
            for index in own.get(id).into_iter().flatten() {
                page.raw(1, "FAMS", &format!("@F{}@", index + 1));
            }
            for index in from.get(id).into_iter().flatten() {
                let (kind, about) = &families[*index].children[id];
                page.raw(1, "FAMC", &format!("@F{}@", index + 1));
                page.line(2, "PEDI", pedigree(*kind));
                let all = |certainty| about.iter().all(|link| link.certainty == certainty);
                if all(Certainty::Certain) {
                    page.line(2, "STAT", "proven");
                } else if all(Certainty::Disputed) {
                    page.line(2, "STAT", "challenged");
                }
                for link in about {
                    if !is_hidden(id) && !is_hidden(&link.parent) {
                        page.raw(2, "_PARE", &format!("@I{}@", number[link.parent.as_str()]));
                        page.link(3, link);
                    }
                }
            }
            for link in steps.get(id).into_iter().flatten() {
                page.raw(1, "ASSO", &format!("@I{}@", number[link.parent.as_str()]));
                page.line(2, "RELA", "Step-parent");
                if !is_hidden(id) && !is_hidden(&link.parent) {
                    page.link(2, link);
                }
            }
        }
        for (index, family) in families.iter().enumerate() {
            page.raw(0, &format!("@F{}@", index + 1), "FAM");
            for (partner, tag) in family.partners.iter().zip(["HUSB", "WIFE"]) {
                page.raw(1, tag, &format!("@I{}@", number[partner]));
            }
            for child in family.children.keys() {
                page.raw(1, "CHIL", &format!("@I{}@", number[child]));
            }
            let open = !family.partners.iter().any(|one| is_hidden(one));
            for couple in &family.couples {
                page.couple(couple, open);
            }
        }
        let used = std::mem::take(&mut page.used);
        let mut sources = 0;
        for (id, title, detail) in &self.sources {
            // A source that only supports withheld details could reveal them.
            if withhold && !used.contains(id.as_str()) {
                leave("Sources that support nothing in this file", 1);
                continue;
            }
            sources += 1;
            page.raw(0, &format!("@S{}@", page.sources[id.as_str()]), "SOUR");
            page.line(1, "TITL", title);
            page.text(1, "NOTE", detail);
        }
        page.line(0, "TRLR", "");
        let exported = Exported {
            people: self.people.len(),
            families: families.len(),
            events: events.len(),
            sources,
            withheld: hidden.len(),
            left_out: left
                .into_iter()
                .map(|(item, count)| LeftOut {
                    item: item.into(),
                    count,
                })
                .collect(),
        };
        Ok((page.out, exported))
    }

    fn person(&self, page: &mut Page<'_>, id: &str, person: &Person) {
        page.line(1, "NAME", &person.name);
        for name in self.names.get(id).into_iter().flatten() {
            page.line(1, "NAME", &name.value);
            page.line(2, "TYPE", &word(name.kind));
            page.line(2, "_CERT", &word(name.certainty));
            page.cite(2, &name.cites);
        }
        let merged = self.merged.get(id).into_iter().flatten();
        for other in merged.clone().filter(|other| other.name != person.name) {
            page.line(1, "NAME", &other.name);
            page.line(2, "TYPE", "aka");
        }
        page.text(1, "NOTE", &person.biography);
        for other in merged {
            page.text(1, "NOTE", &other.biography);
        }
        for fact in self.facts.get(id).into_iter().flatten() {
            let (tag, label) = match fact.kind {
                FactKind::Birth => ("BIRT", ""),
                FactKind::Death => ("DEAT", ""),
                FactKind::Burial => ("BURI", ""),
                FactKind::Residence => ("RESI", ""),
                FactKind::Occupation => ("OCCU", ""),
                FactKind::Education => ("EDUC", ""),
                FactKind::Migration => ("EVEN", "Migration"),
                FactKind::Other => ("EVEN", "Other"),
            };
            let told = matches!(tag, "OCCU" | "EDUC");
            let bare = fact.date.is_none() && fact.place.is_empty();
            page.line(
                1,
                tag,
                match tag {
                    "OCCU" | "EDUC" => &fact.detail,
                    // Without a date or place, `Y` says that it happened.
                    "BIRT" | "DEAT" | "BURI" if bare => "Y",
                    _ => "",
                },
            );
            page.text(2, "TYPE", label);
            page.date(2, "DATE", &fact.date);
            page.text(2, "PLAC", &fact.place);
            page.line(2, "_CERT", &word(fact.certainty));
            if !told {
                page.text(2, "NOTE", &fact.detail);
            }
            page.cite(2, &fact.cites);
        }
    }

    /// GEDCOM ties a child to a couple, while this app ties it to each parent. The
    /// number counts links that say the same twice, which only a merge can leave.
    fn families(&self) -> (Vec<Family<'_>>, usize) {
        fn pair<'a>(one: &'a str, other: &'a str) -> Vec<&'a str> {
            let mut pair = vec![one, other];
            pair.sort_unstable();
            pair
        }
        let new = |partners| Family {
            partners,
            couples: Vec::new(),
            children: BTreeMap::new(),
        };
        let mut families: Vec<Family<'_>> = Vec::new();
        let mut known = HashMap::<Vec<&str>, Vec<usize>>::new();
        for couple in &self.couples {
            let key = pair(&couple.people[0], &couple.people[1]);
            let places = known.entry(key.clone()).or_default();
            if places.is_empty() {
                places.push(families.len());
                families.push(new(key));
            }
            families[places[0]].couples.push(couple);
        }
        let mut repeated = 0;
        let mut seen = HashSet::new();
        let mut children = BTreeMap::<(&str, String), Vec<&Link>>::new();
        for link in self
            .links
            .iter()
            .filter(|link| link.kind != ParentKind::Step)
        {
            let kind = word(link.kind);
            let first = seen.insert((&link.parent, &link.child, kind.clone()));
            // Someone can be a guardian more than once, for separate periods.
            if first || link.kind == ParentKind::Guardian {
                children.entry((&link.child, kind)).or_default().push(link);
            } else {
                repeated += 1;
            }
        }
        for ((child, _), links) in children {
            let mut groups: Vec<Vec<&Link>> = Vec::new();
            for link in &links {
                let fits = groups.iter_mut().find(|group| {
                    group.len() == 1
                        && group[0].parent != link.parent
                        && (links.len() == 2
                            || known.contains_key(&pair(&group[0].parent, &link.parent)))
                });
                match fits {
                    Some(group) => group.push(link),
                    None => groups.push(vec![link]),
                }
            }
            for mut group in groups {
                group.sort_by(|one, other| one.parent.cmp(&other.parent));
                let key: Vec<&str> = group.iter().map(|link| link.parent.as_str()).collect();
                let places = known.entry(key.clone()).or_default();
                let free = places
                    .iter()
                    .copied()
                    .find(|place| !families[*place].children.contains_key(child));
                let place = free.unwrap_or_else(|| {
                    places.push(families.len());
                    families.push(new(key));
                    families.len() - 1
                });
                families[place]
                    .children
                    .insert(child, (group[0].kind, group));
            }
        }
        (families, repeated)
    }
}

fn pedigree(kind: ParentKind) -> &'static str {
    match kind {
        ParentKind::Adoptive => "adopted",
        ParentKind::Guardian => "foster",
        ParentKind::Biological | ParentKind::Step => "birth",
    }
}

struct Page<'a> {
    out: String,
    /// The number of each source.
    sources: HashMap<&'a str, usize>,
    used: HashSet<String>,
}

impl Page<'_> {
    fn line(&mut self, level: usize, tag: &str, value: &str) {
        write(&mut self.out, level, tag, value);
    }
    /// A pointer, which must keep its single `@`.
    fn raw(&mut self, level: usize, tag: &str, value: &str) {
        self.out.push_str(&format!("{level} {tag} {value}\r\n"));
    }
    /// A line that is left out when there is nothing to say.
    fn text(&mut self, level: usize, tag: &str, value: &str) {
        if !value.trim().is_empty() {
            self.line(level, tag, value);
        }
    }
    fn date(&mut self, level: usize, tag: &str, date: &Option<FamilyDate>) {
        if let Some(date) = date {
            self.line(level, tag, &write_date(date));
        }
    }
    fn cite(&mut self, level: usize, cites: &[Cite]) {
        for cite in cites {
            let source = format!("@S{}@", self.sources[cite.source.as_str()]);
            self.used.insert(cite.source.clone());
            self.raw(level, "SOUR", &source);
            // A place in a source is one short line in the standard.
            let short = cite.detail.chars().count() <= 248 && !cite.detail.contains('\n');
            self.text(level + 1, if short { "PAGE" } else { "NOTE" }, &cite.detail);
        }
    }
    fn link(&mut self, level: usize, link: &Link) {
        self.line(level, "_CERT", &word(link.certainty));
        self.date(level, "_FROM", &link.started);
        self.date(level, "_TO", &link.ended);
        self.text(level, "NOTE", &link.detail);
        self.cite(level, &link.cites);
    }
    fn event(&mut self, number: usize, event: &Event) {
        self.line(1, "EVEN", "");
        self.line(2, "TYPE", &event.title);
        self.date(2, "DATE", &event.started);
        self.text(2, "PLAC", &event.place);
        self.text(2, "NOTE", &event.detail);
        self.line(2, "_EVID", &format!("E{number}"));
        self.line(2, "_KIND", &word(event.kind));
        self.date(2, "_ENDED", &event.ended);
        self.line(2, "_CERT", &word(event.certainty));
        self.cite(2, &event.cites);
    }
    fn couple(&mut self, couple: &Couple, open: bool) {
        match couple.kind {
            PartnerKind::Marriage => self.line(1, "MARR", "Y"),
            PartnerKind::Partnership => {
                self.line(1, "EVEN", "");
                self.line(2, "TYPE", "Partnership");
            }
        }
        if !open {
            return;
        }
        self.date(2, "DATE", &couple.started);
        self.line(2, "_CERT", &word(couple.certainty));
        self.text(2, "NOTE", &couple.detail);
        self.cite(2, &couple.cites);
        let label = match couple.ending {
            Ending::None => return,
            Ending::Divorce => {
                self.line(1, "DIV", "Y");
                ""
            }
            Ending::Annulment => {
                self.line(1, "ANUL", "Y");
                ""
            }
            Ending::Separation => "Separation",
            Ending::Death => "Ended by death",
            Ending::Unknown => "Ended",
        };
        if !label.is_empty() {
            self.line(1, "EVEN", "");
            self.line(2, "TYPE", label);
        }
        self.date(2, "DATE", &couple.ended);
    }
}

/// Write a new file and never replace one. The text is read back before it is kept.
/// Only the file created here can be published or removed. Its creation record holds no family
/// details, chosen filename or path.
pub(super) fn save(
    text: &str,
    scope: &WorkspaceScope<'_>,
    destination: &Path,
) -> Result<(), Error> {
    publish(
        stage(text, || StagedOutput::new_export(destination))?,
        scope,
    )
}

/// Dropping the result cancels the export.
pub(super) fn stage(
    text: &str,
    create: impl FnOnce() -> Result<StagedOutput, String>,
) -> Result<StagedOutput, Error> {
    parse(text).map_err(|_| Error::FAILED)?;
    let mut staged = create().map_err(|_| PLACE)?;
    staged
        .file()
        .write_all(text.as_bytes())
        .map_err(|_| PLACE)?;
    Ok(staged)
}

pub(super) fn publish(staged: StagedOutput, scope: &WorkspaceScope<'_>) -> Result<(), Error> {
    scope.publish_checked(|| staged.commit().map(|_| ()).map_err(|_| PLACE))
}
