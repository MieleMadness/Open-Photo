//! Reads a GEDCOM file into a plan, and saves a reviewed plan as a new family.
//!
//! Nothing is guessed. What has no place here is counted and named. A date that
//! cannot be kept exactly keeps its original words beside it.
use super::{
    check_store,
    date::FamilyDate,
    gedcom::{decode, from_word, parse, read_date, word, Node, UNREADABLE},
    profiles::{Certainty, Editor, Ending, EventKind, FactKind, NameKind, ParentKind, PartnerKind},
    Code, Error, WorkspaceScope,
};
use rusqlite::{params, Connection, Transaction, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::File,
    io::Read,
    path::Path,
};

const LIMIT: u64 = 64 * 1024 * 1024;

const LARGE: Error = Error::new(
    Code::InvalidRecord,
    "This GEDCOM file is larger than 64 MB. Export a smaller part of the family.",
);
const EMPTY: Error = Error::new(Code::InvalidRecord, "This GEDCOM file contains no people.");
const DIFFERENT: Error = Error::new(
    Code::RecordChanged,
    "The GEDCOM file changed after the preview. Nothing was saved. Preview it again.",
);
const TANGLED: Error = Error::new(
    Code::InvalidRecord,
    "In this file someone is their own ancestor, parent or partner. Nothing was saved. Correct it in the program that made it.",
);

/// Counted when a record points to someone the file does not contain.
const GONE: &str = "People who are missing from the file";

#[derive(Clone, Debug, Default)]
struct Cite {
    source: usize,
    detail: String,
}
#[derive(Debug)]
struct Name {
    kind: NameKind,
    value: String,
    certainty: Certainty,
    cites: Vec<Cite>,
}
#[derive(Debug)]
struct Fact {
    kind: FactKind,
    date: Option<FamilyDate>,
    place: String,
    detail: String,
    certainty: Certainty,
    cites: Vec<Cite>,
}
/// What is known about one parent link.
#[derive(Clone, Debug)]
struct Link {
    certainty: Certainty,
    started: Option<FamilyDate>,
    ended: Option<FamilyDate>,
    detail: Vec<String>,
    cites: Vec<Cite>,
}
impl Link {
    const NONE: Self = Self {
        certainty: Certainty::Unknown,
        started: None,
        ended: None,
        detail: Vec::new(),
        cites: Vec::new(),
    };
}
#[derive(Debug)]
struct Parent {
    parent: usize,
    child: usize,
    kind: ParentKind,
    link: Link,
}
#[derive(Debug, Default)]
struct Person {
    name: String,
    biography: Vec<String>,
    names: Vec<Name>,
    facts: Vec<Fact>,
}
#[derive(Debug)]
struct Couple {
    people: [usize; 2],
    kind: PartnerKind,
    started: Option<FamilyDate>,
    ended: Option<FamilyDate>,
    ending: Ending,
    detail: Vec<String>,
    certainty: Certainty,
    cites: Vec<Cite>,
}
#[derive(Debug)]
struct Shared {
    kind: EventKind,
    title: String,
    started: Option<FamilyDate>,
    ended: Option<FamilyDate>,
    place: String,
    detail: String,
    certainty: Certainty,
    people: Vec<usize>,
    cites: Vec<Cite>,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct LeftOut {
    pub(super) item: String,
    pub(super) count: usize,
}

/// What an import would save. `fingerprint` ties it to the file that was read.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Preview {
    pub(super) fingerprint: String,
    pub(super) people: usize,
    pub(super) couples: usize,
    pub(super) parents: usize,
    pub(super) facts: usize,
    pub(super) events: usize,
    pub(super) sources: usize,
    /// Parent links that do not say how they are related. They are saved as
    /// biological, with a certainty that is not stated.
    pub(super) assumed: usize,
    /// Details that this app leaves out for privacy. Their kind is not named.
    pub(super) private: usize,
    pub(super) left_out: Vec<LeftOut>,
}

#[derive(Debug, Default)]
pub(super) struct Plan {
    fingerprint: String,
    people: Vec<Person>,
    parents: Vec<Parent>,
    couples: Vec<Couple>,
    events: Vec<Shared>,
    sources: Vec<(String, String)>,
    /// Sources written in place, by title.
    inline: HashMap<String, usize>,
    assumed: usize,
    private: usize,
    left_out: BTreeMap<String, usize>,
}

/// How one child belongs to one family record.
struct Pedigree {
    kind: Option<ParentKind>,
    link: Link,
    /// What this app wrote about one of the two parents.
    parents: HashMap<usize, Link>,
    disproven: bool,
}

/// Records that others point to.
#[derive(Default)]
struct Index<'a> {
    people: HashMap<&'a str, usize>,
    sources: HashMap<&'a str, usize>,
    notes: HashMap<&'a str, &'a Node>,
    /// For each family record, its children as their own records describe it.
    pedigrees: HashMap<&'a str, HashMap<usize, Pedigree>>,
    shared: HashMap<String, usize>,
}

struct Moment {
    date: Option<FamilyDate>,
    place: String,
    detail: String,
    label: String,
    certainty: Certainty,
    cites: Vec<Cite>,
}

/// Health details and identity numbers have no place in an ordinary family tree.
fn is_private(node: &Node) -> bool {
    const TAGS: [&str; 9] = [
        "CAUS", "DSCR", "SSN", "IDNO", "_MDCL", "_MEDC", "_HEAL", "_DNA", "_WEIG",
    ];
    const WORDS: [&str; 10] = [
        "medical",
        "health",
        "illness",
        "disease",
        "diagnos",
        "blood type",
        "cause of death",
        "dna",
        "disabil",
        "social security",
    ];
    let label = node.child("TYPE").map(Node::text).unwrap_or_default();
    let label = label.to_lowercase();
    TAGS.contains(&node.tag.as_str())
        || (matches!(node.tag.as_str(), "EVEN" | "FACT")
            && WORDS.iter().any(|word| label.contains(word)))
}

/// GEDCOM has no pedigree word for step-parents, so they are an association.
fn is_step(node: &Node) -> bool {
    node.child("RELA").is_some_and(|relation| {
        let relation = relation.text().to_lowercase().replace([' ', '-'], "");
        matches!(
            relation.as_str(),
            "stepparent" | "stepfather" | "stepmother"
        )
    })
}

fn join(parts: impl IntoIterator<Item = String>, between: &str) -> String {
    let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(between)
}

/// The plain word for a tag that is kept as text.
fn label(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "BAPM" => "Baptism",
        "CHR" => "Christening",
        "CHRA" => "Adult christening",
        "CONF" => "Confirmation",
        "FCOM" => "First communion",
        "BARM" => "Bar mitzvah",
        "BASM" => "Bas mitzvah",
        "BLES" => "Blessing",
        "ORDN" => "Ordination",
        "ADOP" => "Adoption",
        "CREM" => "Cremation",
        "NATU" => "Naturalization",
        "CENS" => "Census",
        "PROB" => "Probate",
        "WILL" => "Will",
        "RETI" => "Retirement",
        "RELI" => "Religion",
        "TITL" => "Title",
        "NATI" => "Nationality",
        "PROP" => "Property",
        "ENGA" => "Engagement",
        "MARB" => "Marriage banns",
        "MARC" => "Marriage contract",
        "MARL" => "Marriage license",
        "MARS" => "Marriage settlement",
        "DIVF" => "Divorce filed",
        "GRAD" => "Graduation",
        "EMIG" => "Emigration",
        "IMMI" => "Immigration",
        "RESI" => "Residence",
        _ => return None,
    })
}

pub(super) fn read(path: &Path) -> Result<Plan, Error> {
    if crate::vault::excluded_path(path) {
        return Err(UNREADABLE);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|_| UNREADABLE)?;
    if bytes.len() as u64 > LIMIT {
        return Err(LARGE);
    }
    let mut plan = Plan {
        fingerprint: format!("{:x}", Sha256::digest(&bytes)),
        ..Plan::default()
    };
    let records = parse(&decode(&bytes)?)?;
    plan.fill(&records);
    if plan.people.is_empty() {
        return Err(EMPTY);
    }
    Ok(plan)
}

impl Plan {
    pub(super) fn preview(self) -> Preview {
        Preview {
            fingerprint: self.fingerprint,
            people: self.people.len(),
            couples: self.couples.len(),
            parents: self.parents.len(),
            facts: self.people.iter().map(|person| person.facts.len()).sum(),
            events: self.events.len(),
            sources: self.sources.len(),
            assumed: self.assumed,
            private: self.private,
            left_out: self
                .left_out
                .into_iter()
                .map(|(item, count)| LeftOut { item, count })
                .collect(),
        }
    }

    fn skip(&mut self, item: &str) {
        *self.left_out.entry(item.into()).or_default() += 1;
    }

    /// Everything without a place of its own, or that must stay private.
    fn leave(&mut self, node: &Node, parent: &str) {
        if is_private(node) {
            self.private += 1;
        } else {
            self.skip(&format!("{parent}.{}", node.tag));
        }
    }

    fn fit(&mut self, text: String, longest: usize) -> String {
        if text.chars().count() <= longest {
            return text;
        }
        self.skip("Long text, shortened");
        text.chars().take(longest).collect::<String>().trim().into()
    }

    fn fill(&mut self, records: &[Node]) {
        let mut index = Index::default();
        for record in records {
            match record.tag.as_str() {
                "INDI" => {
                    index.people.insert(&record.id, self.people.len());
                    self.people.push(Person::default());
                }
                "NOTE" => {
                    index.notes.insert(&record.id, record);
                }
                _ => {}
            }
        }
        for record in records.iter().filter(|record| record.tag == "SOUR") {
            let source = self.source(&index, record);
            index.sources.insert(&record.id, source);
        }
        let mut next = 0;
        for record in records {
            match record.tag.as_str() {
                "INDI" => {
                    self.person(&mut index, record, next);
                    next += 1;
                }
                "HEAD" | "TRLR" | "SUBM" | "SUBN" | "NOTE" | "SOUR" | "FAM" => {}
                _ => self.leave(record, "File"),
            }
        }
        let mut seen = HashSet::new();
        for record in records.iter().filter(|record| record.tag == "FAM") {
            self.family(&mut index, record, &mut seen);
        }
    }

    fn note(&mut self, index: &Index<'_>, node: &Node) -> String {
        match node.pointer() {
            Some(id) => match index.notes.get(id) {
                Some(note) => note.text(),
                None => {
                    self.skip("Notes that are missing from the file");
                    String::new()
                }
            },
            None => node.text(),
        }
    }

    fn source(&mut self, index: &Index<'_>, record: &Node) -> usize {
        let mut title = record.child("TITL").map(Node::text).unwrap_or_default();
        let mut detail = Vec::new();
        for child in &record.children {
            match child.tag.as_str() {
                "TITL" => {}
                "ABBR" if title.is_empty() => title = child.text(),
                "AUTH" => detail.push(format!("Author: {}", child.text())),
                "PUBL" => detail.push(format!("Publication: {}", child.text())),
                "TEXT" => detail.push(child.text()),
                "NOTE" => detail.push(self.note(index, child)),
                _ => self.leave(child, "SOUR"),
            }
        }
        if title.is_empty() {
            title = "Untitled source".into();
        }
        let source = (self.fit(title, 300), self.fit(join(detail, "\n"), 2000));
        self.sources.push(source);
        self.sources.len() - 1
    }

    fn cite(&mut self, index: &Index<'_>, node: &Node) -> Option<Cite> {
        let source = match node.pointer() {
            Some(id) => match index.sources.get(id) {
                Some(source) => *source,
                None => {
                    self.skip("Sources that are missing from the file");
                    return None;
                }
            },
            // A source written in place has only its text.
            None if node.text().is_empty() => return None,
            None => {
                let title = self.fit(node.text(), 300);
                *self.inline.entry(title.clone()).or_insert_with(|| {
                    self.sources.push((title, String::new()));
                    self.sources.len() - 1
                })
            }
        };
        let mut detail = Vec::new();
        for child in &node.children {
            match child.tag.as_str() {
                "PAGE" | "TEXT" => detail.push(child.text()),
                "NOTE" => detail.push(self.note(index, child)),
                "DATA" => {
                    for part in &child.children {
                        match part.tag.as_str() {
                            "TEXT" => detail.push(part.text()),
                            "DATE" => detail.push(format!("Recorded: {}", part.text())),
                            _ => self.leave(part, "SOUR.DATA"),
                        }
                    }
                }
                _ => self.leave(child, "SOUR"),
            }
        }
        let detail = self.fit(join(detail, "\n"), 2000);
        Some(Cite { source, detail })
    }

    fn moment(&mut self, index: &Index<'_>, node: &Node) -> Moment {
        let mut moment = Moment {
            date: None,
            place: String::new(),
            detail: String::new(),
            label: String::new(),
            certainty: Certainty::Unknown,
            cites: Vec::new(),
        };
        // `Y` only says that the event happened.
        let mut detail = vec![Some(node.text())
            .filter(|text| text != "Y")
            .unwrap_or_default()];
        for child in &node.children {
            match child.tag.as_str() {
                "DATE" => {
                    let (date, exact) = read_date(&child.value);
                    moment.date = date;
                    if !exact && !child.text().is_empty() {
                        detail.push(format!("Date in file: {}", child.text()));
                    }
                }
                "PLAC" => {
                    moment.place = self.fit(child.text().replace('\n', " "), 300);
                    for part in &child.children {
                        self.leave(part, "PLAC");
                    }
                }
                "TYPE" => moment.label = child.text(),
                "NOTE" => detail.push(self.note(index, child)),
                "SOUR" => moment.cites.extend(self.cite(index, child)),
                "_CERT" => moment.certainty = from_word(&child.value).unwrap_or(Certainty::Unknown),
                "_EVID" | "_KIND" | "_ENDED" => {}
                _ => self.leave(child, &node.tag),
            }
        }
        moment.detail = join(detail, "\n");
        moment
    }

    fn person<'a>(&mut self, index: &mut Index<'a>, record: &'a Node, own: usize) {
        let mut person = Person::default();
        for node in &record.children {
            if is_private(node) {
                self.private += 1;
                continue;
            }
            match node.tag.as_str() {
                "NAME" => self.name(index, node, &mut person),
                "NOTE" => person.biography.push(self.note(index, node)),
                "SOUR" => {
                    // A source for the whole person has no single statement here.
                    if let Some(cite) = self.cite(index, node) {
                        let title = self.sources[cite.source].0.clone();
                        person
                            .biography
                            .push(format!("Source: {}", join([title, cite.detail], ", ")));
                    }
                }
                "FAMC" => {
                    if let Some(family) = node.pointer() {
                        let pedigree = self.pedigree(index, node);
                        let children = index.pedigrees.entry(family).or_default();
                        children.insert(own, pedigree);
                    }
                }
                "ASSO" if is_step(node) => match self.known(index, node) {
                    Some(parent) => {
                        let link = self.link(index, node);
                        self.parents.push(Parent {
                            parent,
                            child: own,
                            kind: ParentKind::Step,
                            link,
                        });
                    }
                    None => self.skip(GONE),
                },
                // Family records say the same.
                "FAMS" => {}
                "EVEN" if node.child("_EVID").is_some() => self.shared(index, node, own),
                _ => self.fact(index, node, &mut person),
            }
        }
        if person.name.is_empty() {
            person.name = "Name not recorded".into();
        }
        self.people[own] = person;
    }

    fn name(&mut self, index: &Index<'_>, node: &Node, person: &mut Person) {
        let text = node.text().replace('/', " ");
        let value = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let value = self.fit(value, 200);
        let mut kind = NameKind::Other;
        let mut certainty = Certainty::Unknown;
        let mut cites = Vec::new();
        for child in &node.children {
            match child.tag.as_str() {
                "TYPE" => {
                    kind = match child.text().to_lowercase().as_str() {
                        "birth" | "maiden" => NameKind::Birth,
                        "married" => NameKind::Married,
                        "nickname" => NameKind::Nickname,
                        "religious" => NameKind::Religious,
                        _ => NameKind::Other,
                    }
                }
                // These repeat parts of the name itself.
                "GIVN" | "SURN" | "NPFX" | "NSFX" | "SPFX" => {}
                "NICK" => {
                    let value = self.fit(child.text(), 200);
                    if !value.is_empty() {
                        person.names.push(Name {
                            kind: NameKind::Nickname,
                            value,
                            certainty: Certainty::Unknown,
                            cites: Vec::new(),
                        });
                    }
                }
                "SOUR" => cites.extend(self.cite(index, child)),
                "_CERT" => certainty = from_word(&child.value).unwrap_or(Certainty::Unknown),
                _ => self.leave(child, "NAME"),
            }
        }
        if value.is_empty() {
            return;
        }
        let first = person.name.is_empty();
        if first {
            person.name.clone_from(&value);
        }
        // The first name is the shown one. Its sources need a name record.
        if !first || !cites.is_empty() {
            person.names.push(Name {
                kind,
                value,
                certainty,
                cites,
            });
        }
    }

    fn known(&self, index: &Index<'_>, node: &Node) -> Option<usize> {
        node.pointer().and_then(|id| index.people.get(id)).copied()
    }

    fn link(&mut self, index: &Index<'_>, node: &Node) -> Link {
        let mut link = Link::NONE;
        let mut ended = None;
        for child in &node.children {
            match child.tag.as_str() {
                "_CERT" => link.certainty = from_word(&child.value).unwrap_or(Certainty::Unknown),
                "_FROM" => link.started = read_date(&child.value).0,
                "_TO" => ended = read_date(&child.value).0,
                "NOTE" => link.detail.push(self.note(index, child)),
                "SOUR" => link.cites.extend(self.cite(index, child)),
                "RELA" => {}
                _ => self.leave(child, &node.tag),
            }
        }
        link.ended = keep_order(&link.started, ended, &mut link.detail);
        link
    }

    fn pedigree(&mut self, index: &Index<'_>, node: &Node) -> Pedigree {
        let mut pedigree = Pedigree {
            kind: None,
            link: Link::NONE,
            parents: HashMap::new(),
            disproven: false,
        };
        for child in &node.children {
            let text = child.text().to_lowercase();
            match (child.tag.as_str(), text.as_str()) {
                ("PEDI", "birth") => pedigree.kind = Some(ParentKind::Biological),
                ("PEDI", "adopted") => pedigree.kind = Some(ParentKind::Adoptive),
                ("PEDI", "foster") => pedigree.kind = Some(ParentKind::Guardian),
                ("STAT", "proven") => pedigree.link.certainty = Certainty::Certain,
                ("STAT", "challenged") => pedigree.link.certainty = Certainty::Disputed,
                ("STAT", "disproven") => pedigree.disproven = true,
                ("NOTE", _) => {
                    let note = self.note(index, child);
                    pedigree.link.detail.push(note);
                }
                ("_PARE", _) => {
                    if let Some(parent) = self.known(index, child) {
                        let link = self.link(index, child);
                        pedigree.parents.insert(parent, link);
                    }
                }
                // An unknown relationship must not become a biological one.
                ("PEDI", _) => pedigree.disproven = true,
                _ => self.leave(child, "FAMC"),
            }
        }
        pedigree
    }

    fn fact(&mut self, index: &Index<'_>, node: &Node, person: &mut Person) {
        let kind = match node.tag.as_str() {
            "BIRT" => FactKind::Birth,
            "DEAT" => FactKind::Death,
            "BURI" => FactKind::Burial,
            "RESI" => FactKind::Residence,
            "EMIG" | "IMMI" => FactKind::Migration,
            "OCCU" => FactKind::Occupation,
            "EDUC" | "GRAD" => FactKind::Education,
            "EVEN" | "FACT" => FactKind::Other,
            tag if label(tag).is_some() => FactKind::Other,
            _ => return self.leave(node, "INDI"),
        };
        let moment = self.moment(index, node);
        let (kind, words) = match (node.tag.as_str(), moment.label.as_str()) {
            ("EVEN" | "FACT", "Migration") => (FactKind::Migration, String::new()),
            ("EVEN" | "FACT", "Other") => (kind, String::new()),
            ("RESI", text) => (kind, text.to_owned()),
            (tag, text) => (
                kind,
                join([label(tag).unwrap_or("").into(), text.into()], ", "),
            ),
        };
        let detail = self.fit(join([words, moment.detail], ": "), 2000);
        person.facts.push(Fact {
            kind,
            date: moment.date,
            place: moment.place,
            detail,
            certainty: moment.certainty,
            cites: moment.cites,
        });
    }

    /// This app writes a shared event once for each participant.
    fn shared(&mut self, index: &mut Index<'_>, node: &Node, own: usize) {
        let key = node.child("_EVID").map(Node::text).unwrap_or_default();
        if let Some(event) = index.shared.get(&key) {
            let people = &mut self.events[*event].people;
            if !people.contains(&own) {
                people.push(own);
            }
            return;
        }
        let kind = node.child("_KIND").and_then(|kind| from_word(&kind.value));
        let ended = node
            .child("_ENDED")
            .and_then(|date| read_date(&date.value).0);
        let kind = kind.unwrap_or(EventKind::Other);
        self.event(index, node, kind, "Event", ended, vec![own]);
        index.shared.insert(key, self.events.len() - 1);
    }

    fn event(
        &mut self,
        index: &Index<'_>,
        node: &Node,
        kind: EventKind,
        title: &str,
        ended: Option<FamilyDate>,
        people: Vec<usize>,
    ) {
        let moment = self.moment(index, node);
        let (label, mut detail) = (moment.label.replace('\n', " "), vec![moment.detail]);
        let title = if label.is_empty() {
            title.into()
        } else {
            label
        };
        let ended = keep_order(&moment.date, ended, &mut detail);
        let event = Shared {
            kind,
            title: self.fit(title, 200),
            started: moment.date,
            ended,
            place: moment.place,
            detail: self.fit(join(detail, "\n"), 20_000),
            certainty: moment.certainty,
            people,
            cites: moment.cites,
        };
        self.events.push(event);
    }

    fn family<'a>(
        &mut self,
        index: &mut Index<'a>,
        record: &'a Node,
        seen: &mut HashSet<(usize, usize, String)>,
    ) {
        let mut partners = Vec::new();
        let mut children = Vec::new();
        for node in &record.children {
            let list = match node.tag.as_str() {
                "HUSB" | "WIFE" => &mut partners,
                "CHIL" => &mut children,
                _ => continue,
            };
            match self.known(index, node) {
                Some(person) if !list.contains(&person) => list.push(person),
                Some(_) => {}
                None => self.skip(GONE),
            }
            for child in &node.children {
                self.leave(child, &node.tag);
            }
        }
        let pedigrees = index
            .pedigrees
            .remove(record.id.as_str())
            .unwrap_or_default();
        let listed: HashSet<usize> = children.iter().copied().collect();
        children.extend(pedigrees.keys().filter(|child| !listed.contains(child)));
        children.sort_unstable();
        for child in &children {
            let pedigree = pedigrees.get(child);
            if pedigree.is_some_and(|pedigree| pedigree.disproven) {
                self.skip("Parent links marked as wrong or unsupported");
                continue;
            }
            let stated = pedigree.and_then(|pedigree| pedigree.kind);
            let kind = stated.unwrap_or(ParentKind::Biological);
            for parent in &partners {
                // A guardian can return for another period.
                if kind == ParentKind::Guardian || seen.insert((*parent, *child, word(kind))) {
                    let link =
                        pedigree.map(|known| known.parents.get(parent).unwrap_or(&known.link));
                    self.parents.push(Parent {
                        parent: *parent,
                        child: *child,
                        kind,
                        link: link.cloned().unwrap_or(Link::NONE),
                    });
                    self.assumed += usize::from(stated.is_none());
                }
            }
        }
        self.partnership(index, record, &partners, children.is_empty());
    }

    fn partnership(
        &mut self,
        index: &Index<'_>,
        record: &Node,
        partners: &[usize],
        childless: bool,
    ) {
        let pair = match partners {
            [one, other] => Some([*one, *other]),
            _ => None,
        };
        let first = self.couples.len();
        let mut notes = Vec::new();
        let mut cites = Vec::new();
        for node in &record.children {
            if is_private(node) {
                self.private += 1;
                continue;
            }
            let words = node.child("TYPE").map(Node::text).unwrap_or_default();
            let starts = match (node.tag.as_str(), words.as_str()) {
                ("HUSB" | "WIFE" | "CHIL", _) => continue,
                ("NOTE", _) => {
                    notes.push(self.note(index, node));
                    continue;
                }
                ("SOUR", _) => {
                    cites.extend(self.cite(index, node));
                    continue;
                }
                ("MARR", _) => Ok(PartnerKind::Marriage),
                ("EVEN", "Partnership") => Ok(PartnerKind::Partnership),
                ("DIV", _) => Err((Ending::Divorce, PartnerKind::Marriage)),
                ("ANUL", _) => Err((Ending::Annulment, PartnerKind::Marriage)),
                ("EVEN", "Separation") => Err((Ending::Separation, PartnerKind::Partnership)),
                ("EVEN", "Ended by death") => Err((Ending::Death, PartnerKind::Partnership)),
                ("EVEN", "Ended") => Err((Ending::Unknown, PartnerKind::Partnership)),
                ("EVEN" | "FACT", _) if !partners.is_empty() => {
                    self.event(
                        index,
                        node,
                        EventKind::Other,
                        "Event",
                        None,
                        partners.into(),
                    );
                    continue;
                }
                (tag, _) if label(tag).is_some() && !partners.is_empty() => {
                    let title = label(tag).unwrap_or("Event");
                    let people = partners.into();
                    self.event(index, node, EventKind::Milestone, title, None, people);
                    continue;
                }
                _ => {
                    self.leave(node, "FAM");
                    continue;
                }
            };
            let Some(people) = pair else {
                self.skip("Marriages with only one known partner");
                continue;
            };
            let moment = self.moment(index, node);
            // `MARR` can name a kind, such as a civil or church wedding.
            let named = Some(moment.label.clone()).filter(|_| node.tag != "EVEN");
            let place = Some(moment.place)
                .filter(|place| !place.is_empty())
                .map(|place| format!("Place: {place}"));
            let detail = [named, place, Some(moment.detail)].into_iter().flatten();
            let (kind, ending) = match starts {
                Ok(kind) => (kind, None),
                Err((ending, kind)) => (kind, Some(ending)),
            };
            let open = self.couples[first..]
                .last()
                .is_some_and(|couple| couple.ending == Ending::None);
            if ending.is_none() || !open {
                self.couples.push(Couple {
                    people,
                    kind,
                    started: None,
                    ended: None,
                    ending: Ending::None,
                    detail: Vec::new(),
                    certainty: moment.certainty,
                    cites: Vec::new(),
                });
            }
            let couple = self.couples.last_mut().expect("a couple was added");
            couple.detail.extend(detail);
            couple.cites.extend(moment.cites);
            match ending {
                None => couple.started = moment.date,
                Some(ending) => {
                    couple.ending = ending;
                    couple.ended = keep_order(&couple.started, moment.date, &mut couple.detail);
                }
            }
        }
        // Parents of a child may never have been a couple, so that is not assumed.
        if let (Some(people), true, true) = (pair, childless, self.couples.len() == first) {
            self.couples.push(Couple {
                people,
                kind: PartnerKind::Partnership,
                started: None,
                ended: None,
                ending: Ending::None,
                detail: Vec::new(),
                certainty: Certainty::Unknown,
                cites: Vec::new(),
            });
        }
        if let Some(couple) = self.couples.get_mut(first) {
            couple.detail.extend(notes);
            couple.cites.extend(cites);
        } else {
            for _ in notes.iter().filter(|note| !note.is_empty()) {
                self.skip("FAM.NOTE");
            }
            for _ in cites {
                self.skip("FAM.SOUR");
            }
        }
        for place in first..self.couples.len() {
            let detail = std::mem::take(&mut self.couples[place].detail);
            let detail = self.fit(join(detail, "\n"), 2000);
            self.couples[place].detail = vec![detail];
        }
    }

    /// Save everything as one new family, or nothing.
    pub(super) fn save(
        self,
        db: &mut Connection,
        scope: &WorkspaceScope,
        fingerprint: &str,
        name: &str,
    ) -> Result<String, Error> {
        if self.fingerprint != fingerprint {
            return Err(DIFFERENT);
        }
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_store(&tx, scope)?;
        let dataset: String = tx.query_row(
            "INSERT INTO main.datasets(name) VALUES(?1) RETURNING id",
            [name.trim()],
            |row| row.get(0),
        )?;
        self.insert(&tx, &dataset)?;
        Editor {
            tx: &tx,
            dataset: &dataset,
        }
        .check_links(None)
        .map_err(|error| match error.code {
            Code::InvalidRecord => TANGLED,
            _ => error,
        })?;
        scope.publish(tx, dataset)
    }

    fn insert(mut self, tx: &Transaction<'_>, dataset: &str) -> Result<(), Error> {
        let mut sources = Vec::new();
        for (title, detail) in &self.sources {
            let id: String = tx.query_row(
                "INSERT INTO main.sources(dataset_id,title,detail) VALUES(?1,?2,?3) RETURNING id",
                [dataset, title, detail],
                |row| row.get(0),
            )?;
            sources.push(id);
        }
        let cite = |table: &str, column: &str, target: &str, cites: &[Cite]| {
            for cite in cites {
                tx.prepare_cached(&format!(
                    "INSERT INTO main.{table}(dataset_id,source_id,{column},detail)
                     VALUES(?1,?2,?3,?4)"
                ))?
                .execute([
                    dataset,
                    &sources[cite.source],
                    target,
                    &cite.detail,
                ])?;
            }
            Ok::<_, Error>(())
        };
        let mut people = Vec::new();
        for person in std::mem::take(&mut self.people) {
            let biography = self.fit(join(person.biography, "\n\n"), 20_000);
            let id: String = tx
                .prepare_cached(
                    "INSERT INTO main.persons(dataset_id,display_name,biography)
                     VALUES(?1,?2,?3) RETURNING id",
                )?
                .query_row([dataset, &person.name, &biography], |row| row.get(0))?;
            for name in &person.names {
                let saved: String = tx
                    .prepare_cached(
                        "INSERT INTO main.person_names(dataset_id,person_id,kind,value,certainty)
                         VALUES(?1,?2,?3,?4,?5) RETURNING id",
                    )?
                    .query_row(
                        params![dataset, id, name.kind, name.value, name.certainty],
                        |row| row.get(0),
                    )?;
                cite("citations", "name_id", &saved, &name.cites)?;
            }
            for fact in &person.facts {
                let saved: String = tx
                    .prepare_cached(
                        "INSERT INTO main.person_facts(dataset_id,person_id,kind,date,place,detail,certainty)
                         VALUES(?1,?2,?3,?4,?5,?6,?7) RETURNING id",
                    )?
                    .query_row(
                        params![dataset, id, fact.kind, fact.date, fact.place, fact.detail, fact.certainty],
                        |row| row.get(0),
                    )?;
                cite("citations", "fact_id", &saved, &fact.cites)?;
            }
            people.push(id);
        }
        for Parent {
            parent,
            child,
            kind,
            link,
        } in std::mem::take(&mut self.parents)
        {
            if parent == child {
                return Err(TANGLED);
            }
            let detail = self.fit(join(link.detail, "\n"), 2000);
            let saved: String = tx
                .prepare_cached(
                    "INSERT INTO main.parent_links(dataset_id,parent_id,child_id,kind,started,ended,detail,certainty)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8) RETURNING id",
                )?
                .query_row(
                    params![dataset, people[parent], people[child], kind, link.started, link.ended, detail, link.certainty],
                    |row| row.get(0),
                )?;
            cite("citations", "parent_link_id", &saved, &link.cites)?;
        }
        for couple in &self.couples {
            let [one, other] = couple.people.map(|person| &people[person]);
            let saved: String = tx
                .prepare_cached(
                    "INSERT INTO main.partnerships(dataset_id,first_id,second_id,kind,started,ended,ending,detail,certainty)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) RETURNING id",
                )?
                .query_row(
                    params![
                        dataset,
                        one.min(other),
                        one.max(other),
                        couple.kind,
                        couple.started,
                        couple.ended,
                        couple.ending,
                        couple.detail.concat(),
                        couple.certainty
                    ],
                    |row| row.get(0),
                )?;
            cite("citations", "partnership_id", &saved, &couple.cites)?;
        }
        for event in &self.events {
            let saved: String = tx
                .prepare_cached(
                    "INSERT INTO main.events(dataset_id,kind,title,started,ended,place,detail,certainty)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8) RETURNING id",
                )?
                .query_row(
                    params![
                        dataset,
                        event.kind,
                        event.title,
                        event.started,
                        event.ended,
                        event.place,
                        event.detail,
                        event.certainty
                    ],
                    |row| row.get(0),
                )?;
            for person in &event.people {
                tx.prepare_cached("INSERT INTO main.event_people VALUES(?1,?2,?3)")?
                    .execute([dataset, &saved, &people[*person]])?;
            }
            cite("event_citations", "event_id", &saved, &event.cites)?;
        }
        Ok(())
    }
}

/// An end before its start stays as words, because the file may have either wrong.
fn keep_order(
    started: &Option<FamilyDate>,
    ended: Option<FamilyDate>,
    detail: &mut Vec<String>,
) -> Option<FamilyDate> {
    let reversed =
        matches!((started, &ended), (Some(start), Some(end)) if start.certainly_after(end));
    if !reversed {
        return ended;
    }
    detail.extend(ended.map(|date| format!("End date in file: {date}")));
    None
}
