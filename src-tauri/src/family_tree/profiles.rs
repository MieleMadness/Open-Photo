//! Profiles, relationships and evidence in one dataset.
//!
//! Every reference includes the dataset, so a record can never point into another
//! family. Records are archived, not deleted. A change names the revision it was
//! made from, so an older view cannot overwrite a newer edit. Merging two people
//! moves nothing: one row says who is shown as whom, and removing it is the undo.
use super::{check_store, date::FamilyDate, Code, Error, WorkspaceScope};
use rusqlite::{
    types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef},
    Connection, OptionalExtension, Row, Transaction, TransactionBehavior,
};
use std::collections::{HashMap, HashSet};

const PAGE: usize = 200;

pub(super) const STALE: Error = Error::new(
    Code::RecordChanged,
    "This record changed since it was opened. Nothing was saved. Reload it and try again.",
);
const DATE: Error = Error::new(
    Code::InvalidRecord,
    "Use a year, a year and month, or a full date. The later date must follow the earlier one.",
);
pub(super) const PERSON: Error = Error::new(
    Code::InvalidRecord,
    "Choose a person from this family tree who is not archived or merged into someone else.",
);
const CYCLE: Error = Error::new(
    Code::InvalidRecord,
    "This would make someone their own ancestor. Nothing was saved.",
);
const SELF_LINK: Error = Error::new(
    Code::InvalidRecord,
    "These two people are linked as relatives, so they cannot be the same person. Nothing was saved.",
);
const DUPLICATE: Error = Error::new(
    Code::InvalidRecord,
    "This parent is already recorded for this child.",
);
const SOURCE: Error = Error::new(
    Code::InvalidRecord,
    "Choose a source and a record from this family tree that are not archived.",
);
const UNMERGE: Error = Error::new(
    Code::InvalidRecord,
    "The person who was kept has since been merged too. Undo that later merge first.",
);

/// Fixed words shared by the schema, the native code and the view.
macro_rules! words {
    ($name:ident { $($item:ident = $text:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
        pub enum $name { $(#[serde(rename = $text)] $item),+ }
        impl ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                Ok(match self { $(Self::$item => $text),+ }.into())
            }
        }
        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($text => Ok(Self::$item),)+
                    _ => Err(FromSqlError::InvalidType),
                }
            }
        }
    };
}
words!(Certainty { Unknown = "unknown", Certain = "certain", Probable = "probable", Uncertain = "uncertain", Disputed = "disputed" });
words!(NameKind { Birth = "birth", Married = "married", Nickname = "nickname", Religious = "religious", Other = "other" });
words!(FactKind {
    Birth = "birth", Death = "death", Burial = "burial", Residence = "residence",
    Migration = "migration", Occupation = "occupation", Education = "education", Other = "other",
});
words!(ParentKind { Biological = "biological", Adoptive = "adoptive", Guardian = "guardian", Step = "step" });
words!(PartnerKind { Marriage = "marriage", Partnership = "partnership" });
words!(Ending {
    None = "none", Unknown = "unknown", Divorce = "divorce", Annulment = "annulment",
    Separation = "separation", Death = "death",
});
words!(EventKind { Story = "story", Celebration = "celebration", Travel = "travel", Milestone = "milestone", Other = "other" });

impl ParentKind {
    /// Guardians and step-parents are family history, not lines of descent.
    fn is_ancestry(self) -> bool {
        matches!(self, Self::Biological | Self::Adoptive)
    }
}

/// Tables whose rows can be archived and restored.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Record {
    Person,
    Name,
    Fact,
    ParentLink,
    Partnership,
    Source,
    Citation,
    Photo,
    Event,
    EventCitation,
    EventPhoto,
}

impl Record {
    fn table(self) -> &'static str {
        match self {
            Self::Person => "persons",
            Self::Name => "person_names",
            Self::Fact => "person_facts",
            Self::ParentLink => "parent_links",
            Self::Partnership => "partnerships",
            Self::Source => "sources",
            Self::Citation => "citations",
            Self::Photo => "photo_links",
            Self::Event => "events",
            Self::EventCitation => "event_citations",
            Self::EventPhoto => "event_photos",
        }
    }
}

/// An existing record, as the view last read it.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Edit {
    pub(super) id: String,
    pub(super) revision: i64,
}

/// One change. Without `edit` it adds a record.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    Person {
        edit: Edit,
        name: String,
        biography: String,
    },
    Name {
        edit: Option<Edit>,
        person: String,
        kind: NameKind,
        value: String,
        certainty: Certainty,
    },
    Fact {
        edit: Option<Edit>,
        person: String,
        kind: FactKind,
        date: Option<FamilyDate>,
        place: String,
        detail: String,
        certainty: Certainty,
    },
    ParentLink {
        edit: Option<Edit>,
        parent: String,
        child: String,
        kind: ParentKind,
        started: Option<FamilyDate>,
        ended: Option<FamilyDate>,
        detail: String,
        certainty: Certainty,
    },
    Partnership {
        edit: Option<Edit>,
        people: [String; 2],
        kind: PartnerKind,
        started: Option<FamilyDate>,
        ended: Option<FamilyDate>,
        ending: Ending,
        detail: String,
        certainty: Certainty,
    },
    Source {
        edit: Option<Edit>,
        title: String,
        detail: String,
    },
    Citation {
        edit: Option<Edit>,
        source: String,
        record: Record,
        target: String,
        detail: String,
    },
    /// `people` are the first participants of a new event. An edit leaves it empty.
    Event {
        edit: Option<Edit>,
        kind: EventKind,
        title: String,
        started: Option<FamilyDate>,
        ended: Option<FamilyDate>,
        place: String,
        detail: String,
        certainty: Certainty,
        #[serde(default)]
        people: Vec<String>,
    },
    /// The linked photo that stands for someone, or none.
    Portrait {
        person: String,
        photo: Option<String>,
    },
    Participant {
        event: Edit,
        person: String,
        present: bool,
    },
    Archive {
        record: Record,
        edit: Edit,
        archived: bool,
    },
    /// Show `person` as part of `into` until the merge is undone.
    Merge {
        person: String,
        into: String,
    },
    Unmerge {
        person: String,
    },
}

pub(super) type Column<'a> = (&'static str, &'a dyn ToSql);

pub(super) struct Editor<'a> {
    pub(super) tx: &'a Transaction<'a>,
    pub(super) dataset: &'a str,
}

pub(super) fn apply(
    db: &mut Connection,
    scope: &WorkspaceScope,
    dataset: &str,
    change: &Change,
) -> Result<String, Error> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    check_store(&tx, scope)?;
    let id = Editor { tx: &tx, dataset }.apply(change)?;
    scope.publish(tx, id)
}

impl Editor<'_> {
    fn apply(&self, change: &Change) -> Result<String, Error> {
        match change {
            Change::Person {
                edit,
                name,
                biography,
            } => self.save(
                Record::Person,
                Some(edit),
                &[],
                &[("display_name", &name.trim()), ("biography", biography)],
            ),
            Change::Name {
                edit,
                person,
                kind,
                value,
                certainty,
            } => {
                self.require_person(edit, person)?;
                self.save(
                    Record::Name,
                    edit.as_ref(),
                    &[("person_id", person)],
                    &[
                        ("kind", kind),
                        ("value", &value.trim()),
                        ("certainty", certainty),
                    ],
                )
            }
            Change::Fact {
                edit,
                person,
                kind,
                date,
                place,
                detail,
                certainty,
            } => {
                self.require_person(edit, person)?;
                check_period(date, &None)?;
                self.save(
                    Record::Fact,
                    edit.as_ref(),
                    &[("person_id", person)],
                    &[
                        ("kind", kind),
                        ("date", date),
                        ("place", &place.trim()),
                        ("detail", detail),
                        ("certainty", certainty),
                    ],
                )
            }
            Change::ParentLink {
                edit,
                parent,
                child,
                kind,
                started,
                ended,
                detail,
                certainty,
            } => {
                self.require_person(edit, parent)?;
                self.require_person(edit, child)?;
                check_period(started, ended)?;
                let id = self.save(
                    Record::ParentLink,
                    edit.as_ref(),
                    &[("parent_id", parent), ("child_id", child)],
                    &[
                        ("kind", kind),
                        ("started", started),
                        ("ended", ended),
                        ("detail", detail),
                        ("certainty", certainty),
                    ],
                )?;
                self.check_links(Some(&id))?;
                Ok(id)
            }
            Change::Partnership {
                edit,
                people,
                kind,
                started,
                ended,
                ending,
                detail,
                certainty,
            } => {
                let [first, second] = people;
                self.require_person(edit, first)?;
                self.require_person(edit, second)?;
                check_period(started, ended)?;
                // One stored order, so a couple cannot be recorded back to front.
                let (first, second) = (first.min(second), first.max(second));
                let id = self.save(
                    Record::Partnership,
                    edit.as_ref(),
                    &[("first_id", first), ("second_id", second)],
                    &[
                        ("kind", kind),
                        ("started", started),
                        ("ended", ended),
                        ("ending", ending),
                        ("detail", detail),
                        ("certainty", certainty),
                    ],
                )?;
                self.check_links(None)?;
                Ok(id)
            }
            Change::Source {
                edit,
                title,
                detail,
            } => self.save(
                Record::Source,
                edit.as_ref(),
                &[],
                &[("title", &title.trim()), ("detail", detail)],
            ),
            Change::Citation {
                edit,
                source,
                record,
                target,
                detail,
            } => {
                if *record == Record::Event {
                    if edit.is_none()
                        && !(self.is_open(Record::Source, source)?
                            && self.is_open(Record::Event, target)?)
                    {
                        return Err(SOURCE);
                    }
                    return self.cite_event(edit.as_ref(), source, target, detail);
                }
                let column = match record {
                    Record::Name => "name_id",
                    Record::Fact => "fact_id",
                    Record::ParentLink => "parent_link_id",
                    Record::Partnership => "partnership_id",
                    _ => return Err(SOURCE),
                };
                if edit.is_none()
                    && !(self.is_open(Record::Source, source)? && self.is_open(*record, target)?)
                {
                    return Err(SOURCE);
                }
                self.save(
                    Record::Citation,
                    edit.as_ref(),
                    &[("source_id", source), (column, target)],
                    &[("detail", detail)],
                )
            }
            Change::Event {
                edit,
                kind,
                title,
                started,
                ended,
                place,
                detail,
                certainty,
                people,
            } => {
                check_period(started, ended)?;
                if edit.is_some() && !people.is_empty() {
                    return Err(PERSON);
                }
                let id = self.save(
                    Record::Event,
                    edit.as_ref(),
                    &[],
                    &[
                        ("kind", kind),
                        ("title", &title.trim()),
                        ("started", started),
                        ("ended", ended),
                        ("place", &place.trim()),
                        ("detail", detail),
                        ("certainty", certainty),
                    ],
                )?;
                if edit.is_none() {
                    self.add_people(&id, people)?;
                }
                Ok(id)
            }
            Change::Portrait { person, photo } => self.portrait(person, photo.as_deref()),
            Change::Participant {
                event,
                person,
                present,
            } => self.participant(event, person, *present),
            Change::Archive {
                record,
                edit,
                archived,
            } => self.archive(*record, edit, *archived),
            Change::Merge { person, into } => self.merge(person, into),
            Change::Unmerge { person } => self.unmerge(person),
        }
    }

    /// `fixed` columns say what a record is about. An edit must repeat them.
    pub(super) fn save(
        &self,
        record: Record,
        edit: Option<&Edit>,
        fixed: &[Column<'_>],
        values: &[Column<'_>],
    ) -> Result<String, Error> {
        let table = record.table();
        let mut bound: Vec<&dyn ToSql> = vec![&self.dataset];
        let Some(edit) = edit else {
            let columns: Vec<_> = fixed.iter().chain(values).collect();
            let names: Vec<_> = columns.iter().map(|(name, _)| *name).collect();
            let slots: Vec<_> = (2..names.len() + 2)
                .map(|slot| format!("?{slot}"))
                .collect();
            bound.extend(columns.iter().map(|(_, value)| *value));
            return Ok(self.tx.query_row(
                &format!(
                    "INSERT INTO main.{table}(dataset_id,{}) VALUES(?1,{}) RETURNING id",
                    names.join(","),
                    slots.join(",")
                ),
                &*bound,
                |row| row.get(0),
            )?);
        };
        let assignments: Vec<_> = values
            .iter()
            .enumerate()
            .map(|(index, (name, _))| format!("{name}=?{}", index + 2))
            .collect();
        bound.extend(values.iter().map(|(_, value)| *value));
        let mut matches = vec![
            ("id", &edit.id as &dyn ToSql),
            ("revision", &edit.revision),
            ("archived", &0i64),
        ];
        matches.extend(fixed);
        let first = bound.len() + 1;
        let conditions: Vec<_> = matches
            .iter()
            .enumerate()
            .map(|(index, (name, _))| format!("{name}=?{}", first + index))
            .collect();
        bound.extend(matches.iter().map(|(_, value)| *value));
        let changed = self.tx.execute(
            &format!(
                "UPDATE main.{table} SET {},revision=revision+1
                 WHERE dataset_id=?1 AND {}",
                assignments.join(","),
                conditions.join(" AND ")
            ),
            &*bound,
        )?;
        if changed == 1 {
            Ok(edit.id.clone())
        } else {
            Err(STALE)
        }
    }

    pub(super) fn is_open(&self, record: Record, id: &str) -> Result<bool, Error> {
        Ok(self.tx.query_row(
            &format!(
                "SELECT EXISTS(SELECT 1 FROM main.{} WHERE dataset_id=?1 AND id=?2 AND archived=0)",
                record.table()
            ),
            [self.dataset, id],
            |row| row.get(0),
        )?)
    }

    fn merged_into(&self, person: &str) -> Result<Option<String>, Error> {
        Ok(self
            .tx
            .query_row(
                "SELECT kept_id FROM main.person_merges WHERE dataset_id=?1 AND merged_id=?2",
                [self.dataset, person],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// New records belong to someone who is shown. Existing ones keep their person.
    pub(super) fn require_person(&self, edit: &Option<Edit>, person: &str) -> Result<(), Error> {
        if edit.is_none()
            && (!self.is_open(Record::Person, person)? || self.merged_into(person)?.is_some())
        {
            return Err(PERSON);
        }
        Ok(())
    }

    fn archive(&self, record: Record, edit: &Edit, archived: bool) -> Result<String, Error> {
        if record == Record::Person && self.merged_into(&edit.id)?.is_some() {
            return Err(PERSON);
        }
        let changed = self.tx.execute(
            &format!(
                "UPDATE main.{} SET archived=?1,revision=revision+1
                 WHERE dataset_id=?2 AND id=?3 AND revision=?4 AND archived<>?1",
                record.table()
            ),
            rusqlite::params![archived, self.dataset, edit.id, edit.revision],
        )?;
        if changed != 1 {
            return Err(STALE);
        }
        // Other links may have been added while this one was archived.
        match record {
            Record::ParentLink if !archived => self.check_links(Some(&edit.id))?,
            Record::Partnership if !archived => self.check_links(None)?,
            _ => {}
        }
        Ok(edit.id.clone())
    }

    fn merge(&self, person: &str, into: &str) -> Result<String, Error> {
        if person == into {
            return Err(PERSON);
        }
        self.require_person(&None, person)?;
        self.require_person(&None, into)?;
        self.tx.execute(
            "INSERT INTO main.person_merges(dataset_id,merged_id,kept_id) VALUES(?1,?2,?3)",
            [self.dataset, person, into],
        )?;
        self.check_links(None)?;
        Ok(into.into())
    }

    fn unmerge(&self, person: &str) -> Result<String, Error> {
        let kept = self.merged_into(person)?.ok_or(STALE)?;
        if self.merged_into(&kept)?.is_some() {
            return Err(UNMERGE);
        }
        self.tx.execute(
            "DELETE FROM main.person_merges WHERE dataset_id=?1 AND merged_id=?2",
            [self.dataset, person],
        )?;
        Ok(person.into())
    }

    /// Check the whole family as it is shown, with merged people as one person.
    /// `added` is a parent link that must not repeat an existing one. A merge may
    /// leave two such links, because each keeps its own evidence.
    pub(super) fn check_links(&self, added: Option<&str>) -> Result<(), Error> {
        let people = Merges::load(self.tx, self.dataset)?;
        let mut statement = self.tx.prepare(
            "SELECT id,parent_id,child_id,kind FROM main.parent_links
             WHERE dataset_id=?1 AND archived=0",
        )?;
        let links = statement
            .query_map([self.dataset], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, ParentKind>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut statement = self.tx.prepare(
            "SELECT first_id,second_id FROM main.partnerships WHERE dataset_id=?1 AND archived=0",
        )?;
        let couples = statement
            .query_map([self.dataset], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let pairs = links.iter().map(|(_, parent, child, _)| (parent, child));
        if pairs
            .chain(couples.iter().map(|(first, second)| (first, second)))
            .any(|(one, other)| people.shown(one) == people.shown(other))
        {
            return Err(SELF_LINK);
        }
        if let Some((_, parent, child, kind)) = added
            .and_then(|id| links.iter().find(|link| link.0 == id))
            // Someone can be a guardian more than once, for separate periods.
            .filter(|link| link.3 != ParentKind::Guardian)
        {
            let same = links.iter().filter(|link| {
                link.3 == *kind
                    && people.shown(&link.1) == people.shown(parent)
                    && people.shown(&link.2) == people.shown(child)
            });
            if same.count() > 1 {
                return Err(DUPLICATE);
            }
        }
        // Remove people without remaining parents until nobody is left. Whoever
        // stays is on a loop, or descends from one.
        let mut parents = HashMap::<&str, usize>::new();
        let mut children = HashMap::<&str, Vec<&str>>::new();
        for (_, parent, child, _) in links.iter().filter(|link| link.3.is_ancestry()) {
            let (parent, child) = (people.shown(parent), people.shown(child));
            parents.entry(parent).or_default();
            *parents.entry(child).or_default() += 1;
            children.entry(parent).or_default().push(child);
        }
        let mut ready: Vec<&str> = parents
            .iter()
            .filter(|(_, count)| **count == 0)
            .map(|(person, _)| *person)
            .collect();
        let mut cleared = 0;
        while let Some(person) = ready.pop() {
            cleared += 1;
            for child in children.get(person).into_iter().flatten() {
                let count = parents.get_mut(child).expect("every child was counted");
                *count -= 1;
                if *count == 0 {
                    ready.push(child);
                }
            }
        }
        if cleared < parents.len() {
            return Err(CYCLE);
        }
        Ok(())
    }
}

fn check_period(start: &Option<FamilyDate>, end: &Option<FamilyDate>) -> Result<(), Error> {
    let valid = |date: &Option<FamilyDate>| date.as_ref().is_none_or(FamilyDate::is_valid);
    let reversed = matches!((start, end), (Some(start), Some(end)) if start.certainly_after(end));
    if !valid(start) || !valid(end) || reversed {
        return Err(DATE);
    }
    Ok(())
}

/// Who each merged person is shown as.
pub(super) struct Merges(HashMap<String, String>);

impl Merges {
    pub(super) fn load(db: &Connection, dataset: &str) -> rusqlite::Result<Self> {
        db.prepare("SELECT merged_id,kept_id FROM main.person_merges WHERE dataset_id=?1")?
            .query_map([dataset], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()
            .map(Self)
    }

    /// A person is merged only into someone who is shown, so this always ends.
    /// The step limit keeps a hand-edited file from looping forever.
    pub(super) fn shown<'a>(&'a self, person: &'a str) -> &'a str {
        let mut shown = person;
        for _ in 0..self.0.len() {
            match self.0.get(shown) {
                Some(kept) => shown = kept,
                None => break,
            }
        }
        shown
    }

    /// The person shown for `person`, then everyone merged into them.
    pub(super) fn members<'a>(&'a self, person: &'a str) -> Vec<&'a str> {
        let shown = self.shown(person);
        let mut members: Vec<&str> = self
            .0
            .keys()
            .map(String::as_str)
            .filter(|member| self.shown(member) == shown)
            .collect();
        members.sort_unstable();
        members.insert(0, shown);
        members
    }
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Dataset {
    pub(super) id: String,
    pub(super) name: String,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Listed {
    pub(super) id: String,
    pub(super) name: String,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct People {
    pub(super) total: usize,
    pub(super) people: Vec<Listed>,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Person {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) biography: String,
    pub(super) archived: bool,
    pub(super) revision: i64,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Cited {
    pub(super) id: String,
    pub(super) source: String,
    pub(super) title: String,
    pub(super) detail: String,
    pub(super) archived: bool,
    pub(super) revision: i64,
}

impl Cited {
    pub(super) fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            source: row.get(1)?,
            title: row.get(2)?,
            detail: row.get(3)?,
            archived: row.get(4)?,
            revision: row.get(5)?,
        })
    }
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Named {
    pub(super) id: String,
    pub(super) person: String,
    pub(super) kind: NameKind,
    pub(super) value: String,
    pub(super) certainty: Certainty,
    pub(super) archived: bool,
    pub(super) revision: i64,
    pub(super) citations: Vec<Cited>,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Fact {
    pub(super) id: String,
    pub(super) person: String,
    pub(super) kind: FactKind,
    pub(super) date: Option<FamilyDate>,
    pub(super) place: String,
    pub(super) detail: String,
    pub(super) certainty: Certainty,
    pub(super) archived: bool,
    pub(super) revision: i64,
    pub(super) citations: Vec<Cited>,
}

/// `parent` and `child` are the stored people, which an edit repeats. `relative`
/// is the other person as shown now.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct ParentLink {
    pub(super) id: String,
    pub(super) parent: String,
    pub(super) child: String,
    pub(super) relative: Listed,
    pub(super) kind: ParentKind,
    pub(super) started: Option<FamilyDate>,
    pub(super) ended: Option<FamilyDate>,
    pub(super) detail: String,
    pub(super) certainty: Certainty,
    pub(super) archived: bool,
    pub(super) revision: i64,
    pub(super) citations: Vec<Cited>,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Partnership {
    pub(super) id: String,
    pub(super) people: [String; 2],
    pub(super) relative: Listed,
    pub(super) kind: PartnerKind,
    pub(super) started: Option<FamilyDate>,
    pub(super) ended: Option<FamilyDate>,
    pub(super) ending: Ending,
    pub(super) detail: String,
    pub(super) certainty: Certainty,
    pub(super) archived: bool,
    pub(super) revision: i64,
    pub(super) citations: Vec<Cited>,
}

/// Archived records are included and marked, so they can be shown and restored.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Profile {
    pub(super) person: Person,
    /// People shown as this person, with their own names and biographies.
    pub(super) merged: Vec<Person>,
    pub(super) names: Vec<Named>,
    pub(super) facts: Vec<Fact>,
    pub(super) parents: Vec<ParentLink>,
    pub(super) children: Vec<ParentLink>,
    pub(super) partnerships: Vec<Partnership>,
}

pub(super) fn datasets(db: &Connection) -> rusqlite::Result<Vec<Dataset>> {
    db.prepare("SELECT id,name FROM main.datasets ORDER BY name,id")?
        .query_map([], |row| {
            Ok(Dataset {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .collect()
}

pub(super) fn sources(db: &Connection, dataset: &str) -> rusqlite::Result<Vec<Source>> {
    db.prepare(
        "SELECT id,title,detail,archived,revision FROM main.sources
         WHERE dataset_id=?1 ORDER BY title,id",
    )?
    .query_map([dataset], |row| {
        Ok(Source {
            id: row.get(0)?,
            title: row.get(1)?,
            detail: row.get(2)?,
            archived: row.get(3)?,
            revision: row.get(4)?,
        })
    })?
    .collect()
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Source {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) detail: String,
    pub(super) archived: bool,
    pub(super) revision: i64,
}

/// People as shown, by name. The text also finds other names and the names of
/// people merged into someone.
pub(super) fn people(
    db: &Connection,
    dataset: &str,
    text: &str,
    archived: bool,
    offset: usize,
) -> rusqlite::Result<People> {
    let merges = Merges::load(db, dataset)?;
    let wanted = text.trim().to_lowercase();
    let mut found = HashSet::new();
    let mut statement = db.prepare(
        "SELECT id,display_name FROM main.persons WHERE dataset_id=?1
         UNION ALL
         SELECT person_id,value FROM main.person_names WHERE dataset_id=?1 AND archived=0",
    )?;
    let mut rows = statement.query([dataset])?;
    while let Some(row) = rows.next()? {
        let (person, name): (String, String) = (row.get(0)?, row.get(1)?);
        if name.to_lowercase().contains(&wanted) {
            found.insert(merges.shown(&person).to_owned());
        }
    }
    let mut people = db
        .prepare("SELECT id,display_name FROM main.persons WHERE dataset_id=?1 AND archived=?2")?
        .query_map(rusqlite::params![dataset, archived], |row| {
            Ok(Listed {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .filter(|person| {
            person
                .as_ref()
                .map_or(true, |person| found.contains(&person.id))
        })
        .collect::<rusqlite::Result<Vec<_>>>()?;
    people.sort_by_cached_key(|person| (person.name.to_lowercase(), person.id.clone()));
    Ok(People {
        total: people.len(),
        people: people.into_iter().skip(offset).take(PAGE).collect(),
    })
}

/// `None` when this dataset has no such person. A merged person opens the profile
/// they are shown in.
pub(super) fn profile(
    db: &Connection,
    dataset: &str,
    person: &str,
) -> rusqlite::Result<Option<Profile>> {
    let merges = Merges::load(db, dataset)?;
    let shown = merges.shown(person);
    let members = merges.members(person);
    let mut all = members
        .iter()
        .filter_map(|member| load_person(db, dataset, member).transpose())
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if all.first().is_none_or(|person| person.id != shown) {
        return Ok(None);
    }
    let person = all.remove(0);
    let reader = Reader {
        db,
        dataset,
        merges: &merges,
        members: serde_json::json!(members).to_string(),
        shown,
    };
    Ok(Some(Profile {
        person,
        merged: all,
        names: reader.names()?,
        facts: reader.facts()?,
        parents: reader.parent_links("child_id", "parent_id")?,
        children: reader.parent_links("parent_id", "child_id")?,
        partnerships: reader.partnerships()?,
    }))
}

fn load_person(db: &Connection, dataset: &str, id: &str) -> rusqlite::Result<Option<Person>> {
    db.query_row(
        "SELECT id,display_name,biography,archived,revision FROM main.persons
         WHERE dataset_id=?1 AND id=?2",
        [dataset, id],
        |row| {
            Ok(Person {
                id: row.get(0)?,
                name: row.get(1)?,
                biography: row.get(2)?,
                archived: row.get(3)?,
                revision: row.get(4)?,
            })
        },
    )
    .optional()
}

struct Reader<'a> {
    db: &'a Connection,
    dataset: &'a str,
    merges: &'a Merges,
    /// The shown person and everyone merged into them, as a JSON list.
    members: String,
    shown: &'a str,
}

/// Earliest first. Records without a date come last.
pub(super) fn by_date(date: &Option<FamilyDate>, id: &str) -> (bool, String, String) {
    let start = date.as_ref().map(|date| date.start.clone());
    (start.is_none(), start.unwrap_or_default(), id.into())
}

impl Reader<'_> {
    fn rows<T>(
        &self,
        sql: &str,
        read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<Vec<T>> {
        self.db
            .prepare(sql)?
            .query_map([self.dataset, &self.members], read)?
            .collect()
    }

    fn citations(&self, column: &str, id: &str) -> rusqlite::Result<Vec<Cited>> {
        self.db
            .prepare(&format!(
                "SELECT c.id,s.id,s.title,c.detail,c.archived,c.revision
                 FROM main.citations c JOIN main.sources s
                   ON s.dataset_id=c.dataset_id AND s.id=c.source_id
                 WHERE c.dataset_id=?1 AND c.{column}=?2 ORDER BY s.title,c.id"
            ))?
            .query_map([self.dataset, id], Cited::read)?
            .collect()
    }

    fn relative(&self, id: &str) -> rusqlite::Result<Listed> {
        let person = load_person(self.db, self.dataset, self.merges.shown(id))?
            .ok_or(rusqlite::Error::InvalidQuery)?;
        Ok(Listed {
            id: person.id,
            name: person.name,
        })
    }

    fn names(&self) -> rusqlite::Result<Vec<Named>> {
        self.rows(
            "SELECT id,person_id,kind,value,certainty,archived,revision FROM main.person_names
             WHERE dataset_id=?1 AND person_id IN (SELECT value FROM json_each(?2))
             ORDER BY value,id",
            |row| {
                let id: String = row.get(0)?;
                Ok(Named {
                    citations: self.citations("name_id", &id)?,
                    id,
                    person: row.get(1)?,
                    kind: row.get(2)?,
                    value: row.get(3)?,
                    certainty: row.get(4)?,
                    archived: row.get(5)?,
                    revision: row.get(6)?,
                })
            },
        )
    }

    fn facts(&self) -> rusqlite::Result<Vec<Fact>> {
        let mut facts = self.rows(
            "SELECT id,person_id,kind,date,place,detail,certainty,archived,revision
             FROM main.person_facts
             WHERE dataset_id=?1 AND person_id IN (SELECT value FROM json_each(?2))",
            |row| {
                let id: String = row.get(0)?;
                Ok(Fact {
                    citations: self.citations("fact_id", &id)?,
                    id,
                    person: row.get(1)?,
                    kind: row.get(2)?,
                    date: row.get(3)?,
                    place: row.get(4)?,
                    detail: row.get(5)?,
                    certainty: row.get(6)?,
                    archived: row.get(7)?,
                    revision: row.get(8)?,
                })
            },
        )?;
        facts.sort_by_cached_key(|fact| by_date(&fact.date, &fact.id));
        Ok(facts)
    }

    fn parent_links(&self, own: &str, other: &str) -> rusqlite::Result<Vec<ParentLink>> {
        let mut links = self.rows(
            &format!(
                "SELECT id,parent_id,child_id,{other},kind,started,ended,detail,certainty,
                        archived,revision
                 FROM main.parent_links
                 WHERE dataset_id=?1 AND {own} IN (SELECT value FROM json_each(?2))"
            ),
            |row| {
                let id: String = row.get(0)?;
                Ok(ParentLink {
                    citations: self.citations("parent_link_id", &id)?,
                    id,
                    parent: row.get(1)?,
                    child: row.get(2)?,
                    relative: self.relative(&row.get::<_, String>(3)?)?,
                    kind: row.get(4)?,
                    started: row.get(5)?,
                    ended: row.get(6)?,
                    detail: row.get(7)?,
                    certainty: row.get(8)?,
                    archived: row.get(9)?,
                    revision: row.get(10)?,
                })
            },
        )?;
        links.sort_by_cached_key(|link| (link.relative.name.to_lowercase(), link.id.clone()));
        Ok(links)
    }

    fn partnerships(&self) -> rusqlite::Result<Vec<Partnership>> {
        let mut couples = self.rows(
            "SELECT id,first_id,second_id,kind,started,ended,ending,detail,certainty,
                    archived,revision
             FROM main.partnerships
             WHERE dataset_id=?1 AND (first_id IN (SELECT value FROM json_each(?2))
                                   OR second_id IN (SELECT value FROM json_each(?2)))",
            |row| {
                let id: String = row.get(0)?;
                let people: [String; 2] = [row.get(1)?, row.get(2)?];
                let other = usize::from(self.merges.shown(&people[0]) == self.shown);
                Ok(Partnership {
                    citations: self.citations("partnership_id", &id)?,
                    id,
                    relative: self.relative(&people[other])?,
                    people,
                    kind: row.get(3)?,
                    started: row.get(4)?,
                    ended: row.get(5)?,
                    ending: row.get(6)?,
                    detail: row.get(7)?,
                    certainty: row.get(8)?,
                    archived: row.get(9)?,
                    revision: row.get(10)?,
                })
            },
        )?;
        couples.sort_by_cached_key(|couple| by_date(&couple.started, &couple.id));
        Ok(couples)
    }
}
