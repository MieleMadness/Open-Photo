use super::*;
use std::path::PathBuf;

/// A disposable library: a few tiny files, a media index and a People database on disk.
struct Library {
    folder: PathBuf,
    root: String,
    db: Connection,
}

/// A unit vector close to one axis, so faces on the same axis look alike.
fn vector(axis: usize, tilt: f32) -> Vec<f32> {
    let mut values = vec![0.0; 128];
    values[axis] = 1.0;
    values[100] = tilt;
    normalize(&mut values).unwrap();
    values
}

impl Library {
    fn new() -> Self {
        let folder = crate::tests::temp_root();
        let photos = folder.join("photos");
        std::fs::create_dir(&photos).unwrap();
        Connection::open(folder.join("media.sqlite"))
            .unwrap()
            .execute_batch(
                "CREATE TABLE media(root TEXT,path TEXT,modified_unix INTEGER,source_version TEXT,PRIMARY KEY(root,path))",
            )
            .unwrap();
        let root = photos.to_string_lossy().into_owned();
        let db = Self::connect(&folder);
        Self { folder, root, db }
    }
    /// As `open`, without the user's settings.
    fn connect(folder: &Path) -> Connection {
        let db = Connection::open(folder.join("people.sqlite")).unwrap();
        initialize_database(&db).unwrap();
        crate::search_providers::attach_current(&db, &folder.join("media.sqlite")).unwrap();
        crate::search_providers::prepare_scope(&db, &[]).unwrap();
        db
    }
    fn restart(&mut self) {
        self.db = Self::connect(&self.folder);
    }
    fn photo_in(&self, root: &str, file: &str, vectors: &[Vec<f32>]) -> String {
        let path = Path::new(root).join(file);
        std::fs::write(&path, b"generated").unwrap();
        let path = path.to_string_lossy().into_owned();
        Connection::open(self.folder.join("media.sqlite"))
            .unwrap()
            .execute("INSERT INTO media VALUES(?1,?2,10,'v')", [root, &path])
            .unwrap();
        self.db
            .execute(
                "INSERT INTO ai_source_versions VALUES(?1,?2,'v')",
                [root, &path],
            )
            .unwrap();
        for (index, vector) in vectors.iter().enumerate() {
            self.db
                .execute(
                    "INSERT INTO face_embeddings VALUES(?1,?2,?3,10,'d','e',0,0,1,1,1,x'',128,?4)",
                    params![root, path, index as i64, encode_f32(vector)],
                )
                .unwrap();
        }
        path
    }
    fn photo(&self, file: &str, vectors: &[Vec<f32>]) -> String {
        self.photo_in(&self.root, file, vectors)
    }
    /// Group and save as the People screen does.
    fn groups_in(&mut self, workspace: &str, root: &str) -> Vec<PersonGroup> {
        let identities = Identities::load(&self.db, workspace).unwrap();
        let (tx, groups) =
            stage_people_groups(&mut self.db, "e", &[root.into()], None, &[], &identities).unwrap();
        tx.commit().unwrap();
        identities.present(groups)
    }
    fn groups(&mut self) -> Vec<PersonGroup> {
        let root = self.root.clone();
        self.groups_in("one", &root)
    }
    /// The person shown for a face, as (ID, name).
    fn person(&mut self, path: &str) -> Option<(String, String)> {
        self.groups()
            .into_iter()
            .find(|group| group.members.iter().any(|face| face.path == path))
            .map(|group| (group.id, group.name))
    }
    fn id(&mut self, path: &str) -> String {
        self.person(path).unwrap().0
    }
    fn name(&self, id: &str, name: &str) {
        self.db
            .execute("UPDATE people SET name=?2 WHERE id=?1", [id, name])
            .unwrap();
    }
    fn change_in(
        &mut self,
        workspace: &str,
        person: &str,
        into: Option<&str>,
    ) -> Result<(), String> {
        let roots = [self.root.clone()];
        Scope {
            workspace,
            roots: &roots,
            embedder_key: "e",
        }
        .stage(&mut self.db, person, into)?
        .commit()
        .map_err(|e| e.to_string())
    }
    fn merge(&mut self, person: &str, into: &str) -> Result<(), String> {
        self.change_in("one", person, Some(into))
    }
    fn hide(&mut self, person: &str) -> Result<(), String> {
        self.change_in("one", person, None)
    }
    fn changes(&self) -> Vec<PeopleChange> {
        let roots = [self.root.clone()];
        let scope = Scope {
            workspace: "one",
            roots: &roots,
            embedder_key: "e",
        };
        active_changes(&self.db, &scope).unwrap()
    }
    /// The change that merged or hid this person.
    fn change_id(&self, person: &str) -> i64 {
        self.changes()
            .iter()
            .find(|change| change.person_id == person)
            .unwrap()
            .id
    }
    fn undo(&mut self, person: &str) -> Result<(), String> {
        let id = self.change_id(person);
        stage_undo(&mut self.db, "one", id)?
            .commit()
            .map_err(|e| e.to_string())
    }
    /// Everything that a merge or hide must leave alone.
    fn saved(&self) -> Vec<String> {
        [
            "SELECT id||'|'||name FROM people ORDER BY id",
            "SELECT face_key||'|'||person_id FROM person_faces ORDER BY face_key",
            "SELECT path||'|'||face_index||'|'||hex(vector) FROM face_embeddings ORDER BY root,path,face_index",
            "SELECT root||'|'||path||'|'||version FROM ai_source_versions ORDER BY root,path",
        ]
        .iter()
        .flat_map(|sql| {
            let mut statement = self.db.prepare(sql).unwrap();
            let rows = statement.query_map([], |row| row.get(0)).unwrap();
            rows.collect::<Result<Vec<String>, _>>().unwrap()
        })
        .collect()
    }
    fn history(&self) -> i64 {
        self.db
            .query_row("SELECT count(*) FROM people_changes", [], |row| row.get(0))
            .unwrap()
    }
    fn found(&self, name: &str) -> usize {
        let identities = Identities::load(&self.db, "one").unwrap();
        // Search looks for the installed model, so relabel these generated faces for it.
        let key = crate::ai_models::face_embedder_key();
        let tx = self.db.unchecked_transaction().unwrap();
        let faces: Vec<(Vec<u8>, String)> = {
            let mut statement = tx
                .prepare("SELECT vector,path FROM face_embeddings")
                .unwrap();
            let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)));
            rows.unwrap().map(Result::unwrap).collect()
        };
        for (vector, _) in &faces {
            tx.execute(
                "UPDATE person_faces SET face_key=?2 WHERE face_key=?1",
                [face_key("e", vector), face_key(&key, vector)],
            )
            .unwrap();
        }
        tx.execute("UPDATE face_embeddings SET embedder_key=?1", [&key])
            .unwrap();
        tx.commit().unwrap();
        let found = crate::search_providers::people_with(
            &self.db,
            &identities,
            std::slice::from_ref(&self.root),
            name,
            || false,
        )
        .unwrap()
        .evidence
        .len();
        for (vector, _) in &faces {
            self.db
                .execute(
                    "UPDATE person_faces SET face_key=?1 WHERE face_key=?2",
                    [face_key("e", vector), face_key(&key, vector)],
                )
                .unwrap();
        }
        self.db
            .execute("UPDATE face_embeddings SET embedder_key='e'", [])
            .unwrap();
        found
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        self.db = Connection::open_in_memory().unwrap();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Ann, Beth and an unnamed person, each in one photo.
fn three() -> (Library, [String; 3], [String; 3]) {
    let mut library = Library::new();
    let photos = [0, 1, 2].map(|axis| library.photo(&format!("{axis}.jpg"), &[vector(axis, 0.0)]));
    library.groups();
    let ids = [0, 1, 2].map(|index: usize| library.id(&photos[index]));
    library.name(&ids[0], "Ann");
    library.name(&ids[1], "Beth");
    (library, photos, ids)
}

#[test]
fn a_merge_survives_restart_and_undo_restores_both_people() {
    let (mut library, photos, [ann, beth, _]) = three();
    let saved = library.saved();
    let file = std::fs::read(&photos[0]).unwrap();
    library.merge(&ann, &beth).unwrap();
    library.restart();
    let groups = library.groups();
    assert_eq!(groups.len(), 2);
    let kept = groups.iter().find(|group| group.id == beth).unwrap();
    assert_eq!(kept.name, "Beth");
    // The kept person's own face comes first and still decides the older name ID.
    let paths: Vec<_> = kept.members.iter().map(|face| &face.path).collect();
    assert_eq!(paths, [&photos[1], &photos[0]]);
    assert!(kept.legacy_id.starts_with("person-"));
    assert_eq!(library.saved(), saved);

    library.restart();
    library.undo(&ann).unwrap();
    library.restart();
    assert_eq!(library.person(&photos[0]), Some((ann, "Ann".into())));
    assert_eq!(library.person(&photos[1]), Some((beth, "Beth".into())));
    assert_eq!(library.saved(), saved);
    assert_eq!(std::fs::read(&photos[0]).unwrap(), file);
    // The undone change stays in the history.
    assert!(library.changes().is_empty());
    assert_eq!(library.history(), 1);
}

#[test]
fn a_hidden_person_stays_hidden_after_restart_until_shown_again() {
    let (mut library, photos, [ann, ..]) = three();
    let saved = library.saved();
    library.hide(&ann).unwrap();
    library.restart();
    assert_eq!(library.groups().len(), 2);
    assert_eq!(library.person(&photos[0]), None);
    let [change] = &library.changes()[..] else {
        panic!("One change expected")
    };
    assert_eq!((change.name.as_str(), change.faces), ("Ann", 1));
    assert_eq!((&change.photo, &change.into_id), (&photos[0], &None));
    library.undo(&ann).unwrap();
    library.restart();
    assert_eq!(library.person(&photos[0]), Some((ann, "Ann".into())));
    assert_eq!(library.saved(), saved);
}

#[test]
fn undo_keeps_names_faces_and_assignments_changed_later() {
    let (mut library, photos, [ann, beth, other]) = three();
    library.merge(&other, &beth).unwrap();
    library.name(&beth, "Elizabeth");
    // Another workspace can name the merged person, and a face can be assigned elsewhere.
    library.name(&other, "Olive");
    let later = library.photo("later.jpg", &[vector(1, 0.01)]);
    library
        .db
        .execute(
            "INSERT INTO person_faces VALUES(?1,?2)",
            [face_key("e", &encode_f32(&vector(1, 0.01))), ann.clone()],
        )
        .unwrap();
    assert_eq!(
        library.person(&photos[2]),
        Some((beth.clone(), "Elizabeth".into()))
    );
    let saved = library.saved();
    library.undo(&other).unwrap();
    assert_eq!(library.saved(), saved);
    assert_eq!(library.person(&photos[2]), Some((other, "Olive".into())));
    assert_eq!(library.person(&photos[1]), Some((beth, "Elizabeth".into())));
    assert_eq!(library.person(&later), Some((ann, "Ann".into())));
}

#[test]
fn undo_is_refused_while_a_later_change_covers_the_kept_person() {
    let (mut library, photos, [ann, beth, other]) = three();
    library.name(&other, "Olive");
    library.merge(&ann, &beth).unwrap();
    library.merge(&beth, &other).unwrap();
    assert_eq!(library.groups().len(), 1);
    let changes = library.changes();
    assert_eq!(
        changes
            .iter()
            .map(|c| (c.name.as_str(), c.faces, c.blocked))
            .collect::<Vec<_>>(),
        [("Beth", 2, false), ("Ann", 1, true)]
    );
    assert!(library
        .undo(&ann)
        .unwrap_err()
        .contains("Undo that change first"));
    assert_eq!(library.groups().len(), 1);
    library.undo(&beth).unwrap();
    assert_eq!(library.person(&photos[0]).unwrap().0, beth);

    library.hide(&beth).unwrap();
    assert!(library
        .undo(&ann)
        .unwrap_err()
        .contains("Undo that change first"));
    assert_eq!(library.person(&photos[0]), None);
    library.undo(&beth).unwrap();
    library.undo(&ann).unwrap();
    assert_eq!(library.groups().len(), 3);
}

#[test]
fn separate_merges_into_one_person_can_be_undone_in_any_order() {
    let (mut library, photos, [ann, beth, other]) = three();
    library.merge(&ann, &beth).unwrap();
    library.merge(&other, &beth).unwrap();
    library.undo(&ann).unwrap();
    assert_eq!(library.person(&photos[0]).unwrap().0, ann);
    assert_eq!(library.person(&photos[2]).unwrap().0, beth);
}

#[test]
fn invalid_or_outdated_requests_change_nothing() {
    let (mut library, _, [ann, beth, other]) = three();
    let foreign = library.folder.join("foreign");
    std::fs::create_dir(&foreign).unwrap();
    let foreign = foreign.to_string_lossy().into_owned();
    library.photo_in(&foreign, "far.jpg", &[vector(9, 0.0)]);
    let far = library.groups_in("two", &foreign)[0].id.clone();
    assert!(library.merge(&ann, &ann).is_err());
    // A name would disappear from search.
    assert!(library
        .merge(&ann, &other)
        .unwrap_err()
        .contains("named person"));
    for (person, into) in [(&far, Some(&ann)), (&ann, Some(&far)), (&far, None)] {
        let result = library.change_in("one", person, into.map(String::as_str));
        assert_eq!(result.unwrap_err(), UNAVAILABLE);
    }
    assert_eq!(library.hide("missing").unwrap_err(), UNAVAILABLE);
    assert_eq!(library.history(), 0);

    library.merge(&ann, &beth).unwrap();
    assert!(library.merge(&ann, &beth).is_err());
    assert!(library.merge(&beth, &ann).is_err()); // Never a loop.
    assert!(library.hide(&ann).is_err());
    library.hide(&other).unwrap();
    assert!(library.hide(&other).is_err());
    assert!(library.merge(&beth, &other).is_err());
    assert_eq!(library.history(), 2);

    let id = library.change_id(&ann);
    library.undo(&ann).unwrap();
    assert!(stage_undo(&mut library.db, "one", id).is_err());
    assert!(stage_undo(&mut library.db, "one", 999).is_err());
}

#[test]
fn changes_that_are_not_committed_leave_no_trace() {
    let (mut library, photos, [ann, beth, _]) = three();
    let roots = [library.root.clone()];
    let scope = Scope {
        workspace: "one",
        roots: &roots,
        embedder_key: "e",
    };
    drop(scope.stage(&mut library.db, &ann, Some(&beth)).unwrap());
    library.restart();
    assert_eq!(library.history(), 0);
    assert_eq!(library.groups().len(), 3);

    library.merge(&ann, &beth).unwrap();
    let id = library.change_id(&ann);
    drop(stage_undo(&mut library.db, "one", id).unwrap());
    library.restart();
    assert_eq!(library.person(&photos[0]).unwrap().0, beth);
    // A failed write also rolls back and can be retried.
    library
        .db
        .execute_batch("CREATE TRIGGER full BEFORE UPDATE ON people_changes BEGIN SELECT RAISE(ABORT,'disk full'); END")
        .unwrap();
    assert!(library.undo(&ann).unwrap_err().contains("disk full"));
    assert_eq!(library.person(&photos[0]).unwrap().0, beth);
    library.db.execute_batch("DROP TRIGGER full").unwrap();
    library.undo(&ann).unwrap();
    assert_eq!(library.groups().len(), 3);
}

#[test]
fn another_workspace_with_the_same_folder_is_not_affected() {
    let (mut library, _, [ann, beth, other]) = three();
    let root = library.root.clone();
    library.merge(&ann, &beth).unwrap();
    library.hide(&other).unwrap();
    assert_eq!(library.groups().len(), 1);
    assert_eq!(library.groups_in("two", &root).len(), 3);
    let id = library.change_id(&ann);
    assert!(stage_undo(&mut library.db, "two", id)
        .unwrap_err()
        .contains("another workspace"));
    library.change_in("two", &beth, Some(&ann)).unwrap();
    assert_eq!(library.groups_in("two", &root).len(), 2);
    library.undo(&ann).unwrap();
    assert_eq!(library.groups_in("two", &root).len(), 2);
    assert_eq!(library.groups().len(), 2);
}

#[test]
fn new_faces_never_join_a_group_merged_into_a_named_person() {
    let (mut library, photos, [_, beth, other]) = three();
    library.merge(&other, &beth).unwrap();
    // This face looks like the unnamed group, but nobody confirmed that it is Beth.
    let fresh = library.photo("fresh.jpg", &[vector(2, 0.05)]);
    let suggested = library.person(&fresh).unwrap();
    assert_ne!(suggested.0, beth);
    assert!(suggested.1.is_empty());
    library.undo(&other).unwrap();
    assert_eq!(library.person(&photos[2]).unwrap().0, other);
    assert_eq!(library.person(&fresh).unwrap().0, suggested.0);
}

#[test]
fn a_new_face_joins_unnamed_groups_that_were_merged_together() {
    let mut library = Library::new();
    let mut between = vector(3, 0.0);
    between[4] = 1.0;
    normalize(&mut between).unwrap();
    let first = library.photo("a.jpg", &[vector(3, 0.0)]);
    let second = library.photo("b.jpg", &[vector(4, 0.0)]);
    let (a, b) = (library.id(&first), library.id(&second));
    assert_ne!(a, b);
    library.merge(&a, &b).unwrap();
    let fresh = library.photo("c.jpg", &[between]);
    assert_eq!(library.person(&fresh).unwrap().0, b);
    library.undo(&a).unwrap();
    assert_eq!(library.person(&fresh).unwrap().0, a);
}

#[test]
fn search_and_file_details_follow_merges_and_hides() {
    let (mut library, photos, [ann, beth, other]) = three();
    let names = |library: &Library, path: &str| {
        let identities = Identities::load(&library.db, "one").unwrap();
        named_people(&library.db, &identities, "e", &library.root, path).unwrap()
    };
    library.merge(&ann, &beth).unwrap();
    library.merge(&other, &beth).unwrap();
    assert_eq!((library.found("beth"), library.found("ann")), (3, 0));
    assert_eq!(names(&library, &photos[0]), ["Beth"]);
    assert_eq!(names(&library, &photos[2]), ["Beth"]);
    library.hide(&beth).unwrap();
    assert_eq!((library.found("beth"), library.found("ann")), (0, 0));
    assert!(names(&library, &photos[0]).is_empty());
    for person in [&beth, &ann, &other] {
        library.undo(person).unwrap();
    }
    assert_eq!((library.found("beth"), library.found("ann")), (1, 1));
    assert_eq!(names(&library, &photos[0]), ["Ann"]);
    assert!(names(&library, &photos[2]).is_empty());
}

#[test]
fn missing_people_are_handled_without_losing_a_face() {
    let (mut library, photos, [ann, beth, _]) = three();
    library.merge(&ann, &beth).unwrap();
    library.db.execute_batch("PRAGMA foreign_keys=OFF").unwrap();
    library
        .db
        .execute("DELETE FROM people WHERE id=?1", [&beth])
        .unwrap();
    // Without the kept person the merged one is shown as itself.
    assert_eq!(library.person(&photos[0]).unwrap().0, ann);
    library
        .db
        .execute("DELETE FROM people WHERE id=?1", [&ann])
        .unwrap();
    assert!(library.undo(&ann).unwrap_err().contains("missing"));
    assert_eq!(library.changes().len(), 1);
}

#[test]
fn an_existing_people_database_gains_the_history_without_other_changes() {
    let (library, ..) = three();
    let saved = library.saved();
    library
        .db
        .execute_batch("DROP TABLE people_changes")
        .unwrap();
    initialize_database(&library.db).unwrap();
    initialize_database(&library.db).unwrap();
    assert_eq!(library.history(), 0);
    assert_eq!(library.saved(), saved);
}
