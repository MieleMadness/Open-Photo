//! The family as it is shown: current people and links, with merged people as one.
//! It carries no evidence or biography, so a view can load a whole dataset.
use super::{
    date::FamilyDate,
    profiles::{Certainty, FactKind, Merges, ParentKind, PartnerKind},
};
use rusqlite::Connection;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Node {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) born: Option<FamilyDate>,
    pub(super) died: Option<FamilyDate>,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Descent {
    pub(super) parent: String,
    pub(super) child: String,
    pub(super) kind: ParentKind,
    /// From the best supported record of this link.
    pub(super) certainty: Certainty,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Couple {
    pub(super) people: [String; 2],
    pub(super) kind: PartnerKind,
    /// Whether every recorded period of this kind has ended.
    pub(super) ended: bool,
}

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Graph {
    pub(super) people: Vec<Node>,
    pub(super) parents: Vec<Descent>,
    pub(super) couples: Vec<Couple>,
}

pub(super) fn graph(db: &Connection, dataset: &str) -> rusqlite::Result<Graph> {
    let merges = Merges::load(db, dataset)?;
    let mut people: BTreeMap<String, Node> = db
        .prepare("SELECT id,display_name FROM main.persons WHERE dataset_id=?1 AND archived=0")?
        .query_map([dataset], |row| {
            let id: String = row.get(0)?;
            let node = Node {
                id: id.clone(),
                name: row.get(1)?,
                born: None,
                died: None,
            };
            Ok((id, node))
        })?
        .filter(|person| {
            person
                .as_ref()
                .map_or(true, |(id, _)| merges.shown(id) == id)
        })
        .collect::<rusqlite::Result<_>>()?;

    // Sources can disagree. Show the best supported date. Equal ones keep a fixed order.
    let mut dates = db.prepare(
        "SELECT person_id,kind,date FROM main.person_facts
         WHERE dataset_id=?1 AND archived=0 AND date IS NOT NULL AND kind IN ('birth','death')
         ORDER BY CASE certainty WHEN 'certain' THEN 0 WHEN 'probable' THEN 1
                  WHEN 'unknown' THEN 2 WHEN 'uncertain' THEN 3 ELSE 4 END, id",
    )?;
    let mut rows = dates.query([dataset])?;
    while let Some(row) = rows.next()? {
        let person: String = row.get(0)?;
        if let Some(node) = people.get_mut(merges.shown(&person)) {
            let date: FamilyDate = row.get(2)?;
            match row.get(1)? {
                FactKind::Birth => node.born.get_or_insert(date),
                _ => node.died.get_or_insert(date),
            };
        }
    }

    let mut parents = Vec::new();
    let mut seen = HashMap::new();
    let mut links = db.prepare(
        "SELECT parent_id,child_id,kind,certainty FROM main.parent_links
         WHERE dataset_id=?1 AND archived=0
         ORDER BY CASE certainty WHEN 'certain' THEN 0 WHEN 'probable' THEN 1
                  WHEN 'unknown' THEN 2 WHEN 'uncertain' THEN 3 ELSE 4 END,
                  parent_id,child_id,kind,id",
    )?;
    let mut rows = links.query([dataset])?;
    while let Some(row) = rows.next()? {
        let (parent, child): (String, String) = (row.get(0)?, row.get(1)?);
        let link = Descent {
            parent: merges.shown(&parent).into(),
            child: merges.shown(&child).into(),
            kind: row.get(2)?,
            certainty: row.get(3)?,
        };
        let shown = people.contains_key(&link.parent) && people.contains_key(&link.child);
        let kinds: &mut Vec<ParentKind> = seen
            .entry((link.parent.clone(), link.child.clone()))
            .or_default();
        if shown && !kinds.contains(&link.kind) {
            kinds.push(link.kind);
            parents.push(link);
        }
    }

    let mut couples: Vec<Couple> = Vec::new();
    let mut known: HashMap<([String; 2], bool), usize> = HashMap::new();
    let mut links = db.prepare(
        "SELECT first_id,second_id,kind,ending<>'none' FROM main.partnerships
         WHERE dataset_id=?1 AND archived=0 ORDER BY first_id,second_id,kind,id",
    )?;
    let mut rows = links.query([dataset])?;
    while let Some(row) = rows.next()? {
        let (first, second): (String, String) = (row.get(0)?, row.get(1)?);
        let mut pair = [
            merges.shown(&first).to_owned(),
            merges.shown(&second).to_owned(),
        ];
        pair.sort();
        let (kind, ended): (PartnerKind, bool) = (row.get(2)?, row.get(3)?);
        if !pair.iter().all(|person| people.contains_key(person)) {
            continue;
        }
        match known.get(&(pair.clone(), kind == PartnerKind::Marriage)) {
            Some(&index) => couples[index].ended &= ended,
            None => {
                known.insert((pair.clone(), kind == PartnerKind::Marriage), couples.len());
                couples.push(Couple {
                    people: pair,
                    kind,
                    ended,
                });
            }
        }
    }
    Ok(Graph {
        people: people.into_values().collect(),
        parents,
        couples,
    })
}
