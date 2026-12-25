//! Shared events, and one timeline of events, facts and partnerships.
use super::{
    date::FamilyDate,
    profiles::{
        by_date, Certainty, Cited, Edit, Editor, EventKind, FactKind, Listed, Merges, PartnerKind,
        Record, PERSON, STALE,
    },
    Code, Error,
};
use rusqlite::{Connection, OptionalExtension};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

const PAGE: usize = 200;
const PLACES: usize = 500;

const NOBODY: Error = Error::new(
    Code::InvalidRecord,
    "An event needs at least one person. You can remove the whole event instead.",
);
const TWICE: Error = Error::new(
    Code::InvalidRecord,
    "This person is already part of this event.",
);

/// `id` is the stored person, which a later change repeats.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Participant {
    pub(super) id: String,
    pub(super) shown: Listed,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Event {
    pub(super) id: String,
    pub(super) kind: EventKind,
    pub(super) title: String,
    pub(super) started: Option<FamilyDate>,
    pub(super) ended: Option<FamilyDate>,
    pub(super) place: String,
    pub(super) detail: String,
    pub(super) certainty: Certainty,
    pub(super) archived: bool,
    pub(super) revision: i64,
    pub(super) people: Vec<Participant>,
    pub(super) citations: Vec<Cited>,
}

/// What an entry is, with its own word for the kind.
#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(tag = "record", content = "kind", rename_all = "snake_case")]
pub enum Moment {
    Fact(FactKind),
    Partnership(PartnerKind),
    Event(EventKind),
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Entry {
    pub(super) id: String,
    #[serde(flatten)]
    pub(super) moment: Moment,
    /// Only events have a title.
    pub(super) title: String,
    pub(super) started: Option<FamilyDate>,
    pub(super) ended: Option<FamilyDate>,
    pub(super) place: String,
    pub(super) people: Vec<Listed>,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Timeline {
    pub(super) total: usize,
    pub(super) entries: Vec<Entry>,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Place {
    pub(super) place: String,
    pub(super) records: usize,
    pub(super) people: Vec<Listed>,
    pub(super) first: Option<FamilyDate>,
    pub(super) last: Option<FamilyDate>,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Places {
    pub(super) total: usize,
    pub(super) places: Vec<Place>,
}

impl Editor<'_> {
    pub(super) fn add_people(&self, event: &str, people: &[String]) -> Result<(), Error> {
        if people.is_empty() {
            return Err(NOBODY);
        }
        for person in people {
            self.require_person(&None, person)?;
            self.tx.execute(
                "INSERT OR IGNORE INTO main.event_people VALUES(?1,?2,?3)",
                [self.dataset, event, person],
            )?;
        }
        Ok(())
    }

    /// Add or take away one person. The event keeps everyone else.
    pub(super) fn participant(
        &self,
        event: &Edit,
        person: &str,
        present: bool,
    ) -> Result<String, Error> {
        let changed = self.tx.execute(
            "UPDATE main.events SET revision=revision+1
             WHERE dataset_id=?1 AND id=?2 AND revision=?3 AND archived=0",
            rusqlite::params![self.dataset, event.id, event.revision],
        )?;
        if changed != 1 {
            return Err(STALE);
        }
        let stored: Vec<String> = self
            .tx
            .prepare("SELECT person_id FROM main.event_people WHERE dataset_id=?1 AND event_id=?2")?
            .query_map([self.dataset, &event.id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if present {
            let merges = Merges::load(self.tx, self.dataset)?;
            if stored.iter().any(|known| merges.shown(known) == person) {
                return Err(TWICE);
            }
            self.add_people(&event.id, &[person.to_owned()])?;
        } else {
            if !stored.iter().any(|known| known == person) {
                return Err(PERSON);
            }
            if stored.len() == 1 {
                return Err(NOBODY);
            }
            self.tx.execute(
                "DELETE FROM main.event_people WHERE dataset_id=?1 AND event_id=?2 AND person_id=?3",
                [self.dataset, &event.id, person],
            )?;
        }
        Ok(event.id.clone())
    }

    pub(super) fn cite_event(
        &self,
        edit: Option<&Edit>,
        source: &str,
        event: &str,
        detail: &str,
    ) -> Result<String, Error> {
        self.save(
            Record::EventCitation,
            edit,
            &[("source_id", &source), ("event_id", &event)],
            &[("detail", &detail)],
        )
    }
}

/// `None` when this dataset has no such event.
pub(super) fn event(db: &Connection, dataset: &str, id: &str) -> rusqlite::Result<Option<Event>> {
    let merges = Merges::load(db, dataset)?;
    let found = db
        .query_row(
            "SELECT id,kind,title,started,ended,place,detail,certainty,archived,revision
             FROM main.events WHERE dataset_id=?1 AND id=?2",
            [dataset, id],
            |row| {
                Ok(Event {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    title: row.get(2)?,
                    started: row.get(3)?,
                    ended: row.get(4)?,
                    place: row.get(5)?,
                    detail: row.get(6)?,
                    certainty: row.get(7)?,
                    archived: row.get(8)?,
                    revision: row.get(9)?,
                    people: Vec::new(),
                    citations: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut event) = found else {
        return Ok(None);
    };
    let mut names =
        db.prepare("SELECT display_name FROM main.persons WHERE dataset_id=?1 AND id=?2")?;
    event.people = db
        .prepare("SELECT person_id FROM main.event_people WHERE dataset_id=?1 AND event_id=?2")?
        .query_map([dataset, id], |row| row.get::<_, String>(0))?
        .map(|person| {
            let person = person?;
            let shown = merges.shown(&person).to_owned();
            Ok(Participant {
                shown: Listed {
                    name: names.query_row([dataset, &shown], |row| row.get(0))?,
                    id: shown,
                },
                id: person,
            })
        })
        .collect::<rusqlite::Result<_>>()?;
    event
        .people
        .sort_by_cached_key(|person| (person.shown.name.to_lowercase(), person.id.clone()));
    event.citations = db
        .prepare(
            "SELECT c.id,s.id,s.title,c.detail,c.archived,c.revision
             FROM main.event_citations c JOIN main.sources s
               ON s.dataset_id=c.dataset_id AND s.id=c.source_id
             WHERE c.dataset_id=?1 AND c.event_id=?2 ORDER BY s.title,c.id",
        )?
        .query_map([dataset, id], Cited::read)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(event))
}

/// Dated entries first, earliest at the top. Without `person` it covers the whole
/// family. `archived` lists removed events instead.
pub(super) fn timeline(
    db: &Connection,
    dataset: &str,
    person: Option<&str>,
    archived: bool,
    offset: usize,
) -> rusqlite::Result<Timeline> {
    let entries = entries(db, dataset, person, archived)?;
    Ok(Timeline {
        total: entries.len(),
        entries: entries.into_iter().skip(offset).take(PAGE).collect(),
    })
}

/// Where facts and events took place, with the most records first. A place is the
/// text someone wrote. Only spacing and capitals are ignored, so nothing is guessed.
pub(super) fn places(db: &Connection, dataset: &str) -> rusqlite::Result<Places> {
    let mut places: Vec<Place> = Vec::new();
    let mut known = HashMap::<String, usize>::new();
    let mut present = HashSet::new();
    for entry in entries(db, dataset, None, false)? {
        let text = entry.place.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            continue;
        }
        let index = *known.entry(text.to_lowercase()).or_insert(places.len());
        if index == places.len() {
            places.push(Place {
                place: text,
                records: 0,
                people: Vec::new(),
                first: None,
                last: None,
            });
        }
        let place = &mut places[index];
        place.records += 1;
        for person in entry.people {
            if present.insert((index, person.id.clone())) {
                place.people.push(person);
            }
        }
        // Entries are in order of their start.
        if entry.started.is_some() {
            if place.first.is_none() {
                place.first.clone_from(&entry.started);
            }
            place.last = entry.started;
        }
    }
    places.sort_by_cached_key(|place| (Reverse(place.records), place.place.to_lowercase()));
    let total = places.len();
    places.truncate(PLACES);
    Ok(Places { total, places })
}

fn entries(
    db: &Connection,
    dataset: &str,
    person: Option<&str>,
    archived: bool,
) -> rusqlite::Result<Vec<Entry>> {
    let merges = Merges::load(db, dataset)?;
    let people = db
        .prepare("SELECT id,display_name,archived FROM main.persons WHERE dataset_id=?1")?
        .query_map([dataset], |row| {
            Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
        })?
        .collect::<rusqlite::Result<HashMap<String, (String, bool)>>>()?;
    let wanted = person.map(|person| merges.shown(person));
    // Everyone as shown, once. Whoever is archived only appears in shared events.
    let shown = |stored: &[String], current: bool| -> Option<Vec<Listed>> {
        let mut seen = HashSet::new();
        let ids: Vec<&str> = stored
            .iter()
            .map(|id| merges.shown(id))
            .filter(|id| seen.insert(*id))
            .collect();
        if wanted.is_some_and(|wanted| !seen.contains(wanted)) {
            return None;
        }
        ids.into_iter()
            .map(|id| {
                let (name, hidden) = people.get(id)?;
                (!current || !hidden || wanted == Some(id)).then(|| Listed {
                    id: id.into(),
                    name: name.clone(),
                })
            })
            .collect()
    };
    let mut entries = Vec::new();
    if !archived {
        let mut statement = db.prepare(
            "SELECT id,kind,date,place,person_id FROM main.person_facts
             WHERE dataset_id=?1 AND archived=0",
        )?;
        let mut rows = statement.query([dataset])?;
        while let Some(row) = rows.next()? {
            if let Some(people) = shown(&[row.get(4)?], true) {
                entries.push(Entry {
                    id: row.get(0)?,
                    moment: Moment::Fact(row.get(1)?),
                    title: String::new(),
                    started: row.get(2)?,
                    ended: None,
                    place: row.get(3)?,
                    people,
                });
            }
        }
        let mut statement = db.prepare(
            "SELECT id,kind,started,ended,first_id,second_id FROM main.partnerships
             WHERE dataset_id=?1 AND archived=0",
        )?;
        let mut rows = statement.query([dataset])?;
        while let Some(row) = rows.next()? {
            if let Some(people) = shown(&[row.get(4)?, row.get(5)?], true) {
                entries.push(Entry {
                    id: row.get(0)?,
                    moment: Moment::Partnership(row.get(1)?),
                    title: String::new(),
                    started: row.get(2)?,
                    ended: row.get(3)?,
                    place: String::new(),
                    people,
                });
            }
        }
    }
    let mut present = HashMap::<String, Vec<String>>::new();
    let mut statement = db.prepare(
        "SELECT event_id,person_id FROM main.event_people WHERE dataset_id=?1 ORDER BY 1,2",
    )?;
    let mut rows = statement.query([dataset])?;
    while let Some(row) = rows.next()? {
        present.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    let mut statement = db.prepare(
        "SELECT id,kind,title,started,ended,place FROM main.events
         WHERE dataset_id=?1 AND archived=?2",
    )?;
    let mut rows = statement.query(rusqlite::params![dataset, archived])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let stored = present.get(&id).map(Vec::as_slice).unwrap_or_default();
        if let Some(mut people) = shown(stored, false) {
            people.sort_by_cached_key(|person| (person.name.to_lowercase(), person.id.clone()));
            entries.push(Entry {
                id,
                moment: Moment::Event(row.get(1)?),
                title: row.get(2)?,
                started: row.get(3)?,
                ended: row.get(4)?,
                place: row.get(5)?,
                people,
            });
        }
    }
    entries.sort_by_cached_key(|entry| by_date(&entry.started, &entry.id));
    Ok(entries)
}
