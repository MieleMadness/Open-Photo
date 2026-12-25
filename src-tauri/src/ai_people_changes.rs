//! User-confirmed People merges and hides that can be undone at any time.
//! Each change is one saved row for one workspace, applied when people are read.
//! Saved names and face assignments are never rewritten, so an undo cannot lose
//! them or any later edit. Family Tree links are not read or changed.
use super::*;

const UNAVAILABLE: &str = "This person is no longer available here; refresh People";

pub(super) fn initialize(db: &Connection) -> Result<(), String> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS people_changes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            workspace_id TEXT NOT NULL,
            person_id TEXT NOT NULL,
            into_id TEXT CHECK(into_id<>person_id),
            created_unix INTEGER NOT NULL,
            undone_unix INTEGER
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_people_changes_active
          ON people_changes(workspace_id,person_id) WHERE undone_unix IS NULL;",
    )
    .map_err(|e| e.to_string())
}

/// The active merges and hides of one workspace.
#[derive(Default)]
pub(crate) struct Identities {
    /// Merged person to the kept person and the kept person's current name.
    into: HashMap<String, (String, String)>,
    hidden: HashSet<String>,
}

impl Identities {
    pub(crate) fn load(db: &Connection, workspace: &str) -> Result<Self, String> {
        let mut identities = Self::default();
        let mut statement = db
            .prepare(
                "SELECT c.person_id,c.into_id,p.name FROM people_changes c
                 LEFT JOIN people p ON p.id=c.into_id
                 WHERE c.workspace_id=?1 AND c.undone_unix IS NULL",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = statement.query([workspace]).map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let person: String = row.get(0).map_err(|e| e.to_string())?;
            let into: Option<String> = row.get(1).map_err(|e| e.to_string())?;
            let name: Option<String> = row.get(2).map_err(|e| e.to_string())?;
            match (into, name) {
                (None, _) => {
                    identities.hidden.insert(person);
                }
                (Some(into), Some(name)) => {
                    identities.into.insert(person, (into, name));
                }
                // Without the kept person, show the merged one as itself.
                (Some(_), None) => {}
            }
        }
        Ok(identities)
    }

    /// The person and everyone they were merged into, ending with the kept person.
    fn chain<'a>(&'a self, person: &'a str) -> Vec<&'a str> {
        let mut chain = vec![person];
        while let Some((into, _)) = self.into.get(chain[chain.len() - 1]) {
            if chain.contains(&into.as_str()) {
                break; // Only a damaged table can loop.
            }
            chain.push(into);
        }
        chain
    }

    /// The person whose name covers this one after merges, and that name.
    pub(super) fn kept<'a>(&'a self, person: &'a str, name: &'a str) -> (&'a str, &'a str) {
        match self.chain(person)[..] {
            [.., last, kept] => (kept, &self.into[last].1),
            _ => (person, name),
        }
    }

    /// The kept person and their name, or nothing when they are hidden.
    pub(crate) fn shown<'a>(
        &'a self,
        person: &'a str,
        name: &'a str,
    ) -> Option<(&'a str, &'a str)> {
        let kept = self.kept(person, name);
        (!self.hidden.contains(kept.0)).then_some(kept)
    }

    pub(crate) fn merged(&self) -> Vec<&str> {
        self.into.keys().map(String::as_str).collect()
    }

    /// Combine merged groups and leave out hidden ones. The kept person's faces come first.
    pub(super) fn present(&self, groups: Vec<WorkingGroup>) -> Vec<PersonGroup> {
        let mut shown: Vec<PersonGroup> = Vec::new();
        let mut positions = HashMap::new();
        let (kept, merged): (Vec<_>, Vec<_>) = groups
            .into_iter()
            .partition(|group| !self.into.contains_key(&group.id));
        for group in kept.into_iter().chain(merged) {
            let Some((id, name)) = self.shown(&group.id, &group.name) else {
                continue;
            };
            let position = *positions.entry(id.to_string()).or_insert_with(|| {
                shown.push(PersonGroup {
                    id: id.into(),
                    name: name.into(),
                    // Earlier versions saved names under this ID. Only the kept
                    // person's own faces may claim one.
                    legacy_id: if id == group.id {
                        stable_group_id(&group)
                    } else {
                        String::new()
                    },
                    members: Vec::new(),
                });
                shown.len() - 1
            });
            shown[position]
                .members
                .extend(group.members.into_iter().map(|member| member.face));
        }
        shown
    }
}

struct Scope<'a> {
    workspace: &'a str,
    roots: &'a [String],
    embedder_key: &'a str,
}

#[derive(Default)]
struct Appearance {
    faces: usize,
    path: String,
}

impl Scope<'_> {
    /// People with a current face in this workspace. Merged faces also count for the kept person.
    fn people(
        &self,
        db: &Connection,
        identities: &Identities,
    ) -> Result<HashMap<String, Appearance>, String> {
        let mut statement = db
            .prepare(
                "SELECT f.path,f.vector FROM face_embeddings f JOIN visible_media m ON m.root=f.root AND m.path=f.path AND m.modified_unix=f.modified_unix JOIN ai_source_versions sv ON sv.root=f.root AND sv.path=f.path AND sv.version=m.source_version
                WHERE f.embedder_key=?1 AND f.root IN (SELECT value FROM json_each(?2))
                ORDER BY f.root,f.path,f.face_index",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = statement
            .query(params![
                self.embedder_key,
                serde_json::to_string(self.roots).map_err(|e| e.to_string())?
            ])
            .map_err(|e| e.to_string())?;
        let mut people: HashMap<String, Appearance> = HashMap::new();
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let vector = row.get_ref(1).map_err(|e| e.to_string())?;
            let key = face_key(
                self.embedder_key,
                vector.as_blob().map_err(|e| e.to_string())?,
            );
            let Some((person, _)) = person_for_face(db, &key)? else {
                continue;
            };
            for id in identities.chain(&person) {
                let seen = people.entry(id.into()).or_default();
                if seen.faces == 0 {
                    seen.path = row.get(0).map_err(|e| e.to_string())?;
                }
                seen.faces += 1;
            }
        }
        Ok(people)
    }

    /// Prepare one merge, or a hide when there is nobody to merge into.
    fn stage<'db>(
        &self,
        db: &'db mut Connection,
        person: &str,
        into: Option<&str>,
    ) -> Result<Transaction<'db>, String> {
        if into == Some(person) {
            return Err("Choose two different people to merge".into());
        }
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let identities = Identities::load(&tx, self.workspace)?;
        let present = self.people(&tx, &identities)?;
        for id in std::iter::once(person).chain(into) {
            if active_change(&tx, self.workspace, id)? {
                return Err("This person was already merged or hidden; refresh People".into());
            }
            if !present.contains_key(id) {
                return Err(UNAVAILABLE.into());
            }
        }
        if let Some(into) = into {
            let named = |id| Ok::<_, String>(!person_name(&tx, id)?.ok_or(UNAVAILABLE)?.is_empty());
            if named(person)? && !named(into)? {
                return Err("Keep the named person when merging with an unnamed one".into());
            }
        }
        tx.execute(
            "INSERT INTO people_changes(workspace_id,person_id,into_id,created_unix)
             VALUES(?1,?2,?3,CAST(strftime('%s','now') AS INTEGER))",
            params![self.workspace, person, into],
        )
        .map_err(|e| e.to_string())?;
        Ok(tx)
    }
}

fn person_name(db: &Connection, id: &str) -> Result<Option<String>, String> {
    db.query_row("SELECT trim(name) FROM people WHERE id=?1", [id], |row| {
        row.get(0)
    })
    .optional()
    .map_err(|e| e.to_string())
}

fn active_change(db: &Connection, workspace: &str, person: &str) -> Result<bool, String> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM people_changes
            WHERE workspace_id=?1 AND person_id=?2 AND undone_unix IS NULL)",
        [workspace, person],
        |row| row.get(0),
    )
    .map_err(|e| e.to_string())
}

/// Prepare an undo. The row stays as history. Refuse when the kept person was
/// merged or hidden later, because that later choice covered these faces too.
fn stage_undo<'db>(
    db: &'db mut Connection,
    workspace: &str,
    change: i64,
) -> Result<Transaction<'db>, String> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let (person, into): (String, Option<String>) = tx
        .query_row(
            "SELECT person_id,into_id FROM people_changes
             WHERE id=?1 AND workspace_id=?2 AND undone_unix IS NULL",
            params![change, workspace],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or("This change was already undone or belongs to another workspace; refresh People")?;
    if person_name(&tx, &person)?.is_none() {
        return Err("The saved person is missing, so this change was left as it is".into());
    }
    if let Some(into) = into {
        if active_change(&tx, workspace, &into)? {
            return Err(
                "The kept person was merged or hidden later. Undo that change first".into(),
            );
        }
    }
    tx.execute(
        "UPDATE people_changes SET undone_unix=CAST(strftime('%s','now') AS INTEGER) WHERE id=?1",
        [change],
    )
    .map_err(|e| e.to_string())?;
    Ok(tx)
}

/// One merge or hide that can be undone. `into_id` is empty for a hide.
#[derive(Debug, Serialize)]
pub struct PeopleChange {
    id: i64,
    person_id: String,
    name: String,
    into_id: Option<String>,
    into_name: String,
    created_unix: i64,
    faces: usize,
    /// One current photo of the person, to recognize them without a name.
    photo: String,
    /// The kept person has a later change that must be undone first.
    blocked: bool,
}

/// Newest first.
fn active_changes(db: &Connection, scope: &Scope) -> Result<Vec<PeopleChange>, String> {
    let mut statement = db
        .prepare(
            "SELECT c.id,c.person_id,trim(ifnull(p.name,'')),c.into_id,trim(ifnull(k.name,'')),c.created_unix,
                EXISTS(SELECT 1 FROM people_changes later WHERE later.workspace_id=c.workspace_id
                    AND later.person_id=c.into_id AND later.undone_unix IS NULL)
             FROM people_changes c LEFT JOIN people p ON p.id=c.person_id LEFT JOIN people k ON k.id=c.into_id
             WHERE c.workspace_id=?1 AND c.undone_unix IS NULL ORDER BY c.id DESC",
        )
        .map_err(|e| e.to_string())?;
    let mut changes = statement
        .query_map([scope.workspace], |row| {
            Ok(PeopleChange {
                id: row.get(0)?,
                person_id: row.get(1)?,
                name: row.get(2)?,
                into_id: row.get(3)?,
                into_name: row.get(4)?,
                created_unix: row.get(5)?,
                blocked: row.get(6)?,
                faces: 0,
                photo: String::new(),
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    if changes.is_empty() {
        return Ok(changes);
    }
    let people = scope.people(db, &Identities::load(db, scope.workspace)?)?;
    for change in &mut changes {
        if let Some(seen) = people.get(&change.person_id) {
            change.faces = seen.faces;
            change.photo = seen.path.clone();
        }
    }
    Ok(changes)
}

/// Check Local AI, the workspace and its folders, then open the saved results.
fn open(
    workspace: &str,
    roots: &[String],
) -> Result<(Connection, crate::ai_index::ManualPublication), String> {
    let (excluded, publication) = crate::ai_index::people_scope(Some(workspace), roots)?;
    let db = database()?;
    if !roots.is_empty() {
        crate::search_providers::attach_current(&db, &crate::index::current_database_path()?)?;
        crate::search_providers::prepare_scope(&db, &excluded)?;
    }
    Ok((db, publication))
}

async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| format!("People change failed: {e}"))?
}

fn change(
    workspace: &str,
    roots: &[String],
    person: &str,
    into: Option<&str>,
) -> Result<(), String> {
    let (mut db, publication) = open(workspace, roots)?;
    let scope = Scope {
        workspace,
        roots,
        embedder_key: &crate::ai_models::face_embedder_key(),
    };
    let tx = scope.stage(&mut db, person, into)?;
    publication.commit(|| tx.commit().map_err(|e| e.to_string()))
}

/// Show one person's faces under another person in this workspace.
#[tauri::command]
pub async fn ai_merge_people(
    workspace_id: String,
    roots: Vec<String>,
    person_id: String,
    into_id: String,
) -> Result<(), String> {
    background(move || change(&workspace_id, &roots, &person_id, Some(&into_id))).await
}

/// Leave one person out of People, File Details and person search in this workspace.
#[tauri::command]
pub async fn ai_hide_person(
    workspace_id: String,
    roots: Vec<String>,
    person_id: String,
) -> Result<(), String> {
    background(move || change(&workspace_id, &roots, &person_id, None)).await
}

#[tauri::command]
pub async fn ai_undo_people_change(workspace_id: String, change_id: i64) -> Result<(), String> {
    background(move || {
        let (mut db, publication) = open(&workspace_id, &[])?;
        let tx = stage_undo(&mut db, &workspace_id, change_id)?;
        publication.commit(|| tx.commit().map_err(|e| e.to_string()))
    })
    .await
}

/// The merges and hides that are active in this workspace, newest first.
#[tauri::command]
pub async fn ai_people_changes(
    workspace_id: String,
    roots: Vec<String>,
) -> Result<Vec<PeopleChange>, String> {
    background(move || {
        let (db, publication) = open(&workspace_id, &roots)?;
        let changes = active_changes(
            &db,
            &Scope {
                workspace: &workspace_id,
                roots: &roots,
                embedder_key: &crate::ai_models::face_embedder_key(),
            },
        )?;
        publication.commit(|| Ok(changes))
    })
    .await
}

#[cfg(test)]
#[path = "ai_people_changes_tests.rs"]
mod tests;
