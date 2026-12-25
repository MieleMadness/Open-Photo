use super::{
    photos::{Moved, Owner, Photos, Portrait, Shown, State},
    profile_tests::{archive, dump, merge, unmerge, Family},
    store::Store,
    store_tests::{exclude, include_all, Fixture},
    *,
};
use std::{fs, path::PathBuf};

/// A family beside two disposable library folders. The files only look like media.
pub(super) struct Album {
    pub(super) family: Family,
}

impl Album {
    pub(super) fn new() -> Self {
        let album = Self {
            family: Family::new(),
        };
        for folder in ["Pictures/Trips", "More"] {
            fs::create_dir_all(album.at(folder)).unwrap();
        }
        album.folders(&["Pictures", "More"]);
        album
    }
    pub(super) fn at(&self, path: &str) -> PathBuf {
        path.split('/')
            .fold(self.family.fixture.0.clone(), |all, part| all.join(part))
    }
    pub(super) fn text(&self, path: &str) -> String {
        self.at(path).to_str().unwrap().into()
    }
    pub(super) fn folders(&self, folders: &[&str]) {
        let roots: Vec<_> = folders.iter().map(|folder| self.text(folder)).collect();
        let saved = serde_json::json!([{"id":"one","roots":roots},{"id":"two"}]).to_string();
        self.family
            .settings
            .execute(
                "UPDATE user_data SET value=?1 WHERE key='openphoto.workspaces'",
                [saved],
            )
            .unwrap();
    }
    pub(super) fn exclude(&self, folder: &str) {
        exclude(&self.family.fixture.queue(), "one", &self.text(folder));
    }
    pub(super) fn include_all(&self) {
        include_all(&self.family.fixture.queue());
    }
    pub(super) fn file(&self, path: &str, content: &str) -> String {
        fs::write(self.at(path), content).unwrap();
        self.text(path)
    }
    pub(super) fn try_link(
        &self,
        dataset: &str,
        person: &str,
        file: &str,
    ) -> Result<String, Error> {
        self.try_link_to(dataset, &Owner::Person(person.into()), file)
    }
    pub(super) fn try_link_to(
        &self,
        dataset: &str,
        owner: &Owner,
        file: &str,
    ) -> Result<String, Error> {
        self.family
            .with(|store| {
                store.link_photo(
                    || self.family.fixture.exclusions(),
                    dataset,
                    owner,
                    file,
                    None,
                )
            })
            .map(|id| id.value)
    }
    pub(super) fn link(&self, person: &str, file: &str) -> String {
        self.try_link(&self.family.dataset, person, file).unwrap()
    }
    fn page(&self, person: &str, archived: bool, offset: usize) -> Photos {
        self.page_of(&Owner::Person(person.into()), archived, offset)
    }
    pub(super) fn page_of(&self, owner: &Owner, archived: bool, offset: usize) -> Photos {
        self.family
            .with(|store| {
                store.photos(
                    || self.family.fixture.exclusions(),
                    &self.family.dataset,
                    owner,
                    archived,
                    offset,
                )
            })
            .unwrap()
            .value
    }
    fn portraits(&self, people: &[&String]) -> Vec<Portrait> {
        let people: Vec<String> = people.iter().map(|id| (*id).clone()).collect();
        self.family
            .with(|store| {
                store.portraits(
                    || self.family.fixture.exclusions(),
                    &self.family.dataset,
                    &people,
                )
            })
            .unwrap()
            .value
    }
    pub(super) fn relink(&self, dataset: &str, file: &str, to: &str) -> Result<Moved, Error> {
        self.family
            .with(|store| {
                store.relink_photos(|| self.family.fixture.exclusions(), dataset, file, to)
            })
            .map(|all| all.value)
    }
    fn states(&self, person: &str) -> Vec<State> {
        let photos = self.page(person, false, 0).photos;
        photos.into_iter().map(|photo| photo.state).collect()
    }
}

#[test]
fn people_and_photos_link_many_to_many_without_touching_the_files() {
    let album = Album::new();
    let [avery, casey] = ["Avery", "Casey"].map(|name| album.family.person(name));
    let one = album.file("Pictures/Trips/été.jpg", "first");
    let two = album.file("More/clip.MP4", "second");
    let before: Vec<_> = [&one, &two].map(|path| fs::metadata(path).unwrap()).into();
    let link = album.link(&avery, &one);
    album.link(&avery, &two);
    album.link(&casey, &one);
    // The same file under another spelling is the same link.
    let alias = album.text("Pictures/Trips/../Trips/ÉTÉ.JPG");
    if fs::canonicalize(&alias).is_ok() {
        assert_eq!(album.link(&avery, &alias), link);
    }
    let shown = album.page(&avery, false, 0);
    assert_eq!(shown.total, 2);
    let mut paths: Vec<_> = shown.photos.iter().map(|photo| &photo.path).collect();
    paths.sort_unstable();
    let mut expected = [&one, &two];
    expected.sort_unstable();
    assert_eq!(paths, expected);
    assert!(shown
        .photos
        .iter()
        .all(|photo| photo.state == State::Available && photo.version.starts_with("source-v1:")));
    assert_eq!(album.page(&casey, false, 0).total, 1);
    for (path, (content, before)) in [&one, &two]
        .into_iter()
        .zip(["first", "second"].into_iter().zip(before))
    {
        assert_eq!(fs::read_to_string(path).unwrap(), content);
        assert_eq!(
            fs::metadata(path).unwrap().modified().unwrap(),
            before.modified().unwrap()
        );
    }
}

#[test]
fn unresolved_sources_are_named_and_never_relinked() {
    let album = Album::new();
    let avery = album.family.person("Avery");
    let file = album.file("Pictures/Trips/one.jpg", "original");
    album.link(&avery, &file);
    let saved = album.family.dump();

    let moved = album.at("Pictures/Trips/moved.jpg");
    fs::rename(&file, &moved).unwrap();
    assert_eq!(album.states(&avery), [State::Missing]);
    // Another file at the same place is not the confirmed one.
    fs::write(&file, "a replacement").unwrap();
    assert_eq!(album.states(&avery), [State::Changed]);
    fs::remove_file(&file).unwrap();
    fs::rename(&moved, &file).unwrap();
    assert_eq!(album.states(&avery), [State::Available]);

    album.exclude("Pictures/Trips");
    assert_eq!(album.states(&avery), [State::Excluded]);
    album.include_all();
    album.folders(&["More"]);
    assert_eq!(album.states(&avery), [State::FolderRemoved]);
    album.folders(&["Pictures"]);
    assert_eq!(album.states(&avery), [State::Available]);
    assert_eq!(album.family.dump(), saved);

    // Only choosing the file again accepts its new content.
    fs::write(&file, "edited on purpose").unwrap();
    assert_eq!(album.states(&avery), [State::Changed]);
    album.link(&avery, &file);
    assert_eq!(album.states(&avery), [State::Available]);
    assert_eq!(album.page(&avery, false, 0).total, 1);
}

#[test]
fn a_stored_path_cannot_lead_out_of_its_folder() {
    let album = Album::new();
    let avery = album.family.person("Avery");
    let inside = album.file("Pictures/one.jpg", "inside");
    album.link(&avery, &inside);
    fs::copy(&inside, album.at("outside.jpg")).unwrap();
    let outside = album.text("outside.jpg");
    for path in ["../outside.jpg", outside.as_str()] {
        let store = album.family.with(|store| store.path());
        Connection::open(store)
            .unwrap()
            .execute("UPDATE photo_links SET path=?1", [path])
            .unwrap();
        assert_eq!(album.states(&avery), [State::Missing], "{path}");
    }
}

#[test]
fn only_workspace_media_and_people_of_this_family_can_be_linked() {
    let album = Album::new();
    let [avery, hidden] = ["Avery", "Hidden"].map(|name| album.family.person(name));
    album.family.change(archive("person", &hidden, 1, true));
    let other = album
        .family
        .with(|store| store.add_dataset("Other"))
        .unwrap()
        .value;
    let own = album.family.dataset.clone();
    let good = album.file("Pictures/one.jpg", "one");
    let secret = album.file("Pictures/Trips/two.jpg", "two");
    album.exclude("Pictures/Trips");
    let saved = album.family.dump();
    for (dataset, person, file) in [
        (&own, &avery, album.file("outside.jpg", "x")),
        (&own, &avery, album.file("Pictures/note.txt", "x")),
        (&own, &avery, album.text("Pictures/none.jpg")),
        (&own, &avery, album.text("Pictures")),
        (&own, &avery, secret),
        (&own, &hidden, good.clone()),
        (&other, &avery, good.clone()),
    ] {
        let error = album.try_link(dataset, person, &file).unwrap_err();
        assert_eq!(error.code, Code::InvalidRecord, "{file}");
    }
    assert_eq!(album.family.dump(), saved);
    // A nested workspace folder owns its files.
    album.include_all();
    album.folders(&["Pictures", "Pictures/Trips"]);
    album.link(&avery, &album.text("Pictures/Trips/two.jpg"));
    assert_eq!(
        album.page(&avery, false, 0).photos[0].folder,
        album.text("Pictures/Trips")
    );
}

#[test]
fn links_stay_with_their_person_through_a_merge_and_can_be_removed_and_restored() {
    let album = Album::new();
    let [avery, copy] = ["Avery", "Copy"].map(|name| album.family.person(name));
    let one = album.file("Pictures/one.jpg", "one");
    let two = album.file("Pictures/two.jpg", "two");
    album.link(&avery, &one);
    let link = album.link(&copy, &two);
    album.family.change(merge(&copy, &avery));
    let people = |person: &str| {
        let photos = album.page(person, false, 0).photos;
        photos
            .into_iter()
            .map(|photo| photo.owner)
            .collect::<Vec<_>>()
    };
    assert_eq!(people(&avery), [avery.clone(), copy.clone()]);
    assert_eq!(people(&copy), people(&avery));
    // A merged person cannot gain links of their own.
    assert!(album.try_link(&album.family.dataset, &copy, &one).is_err());
    album.family.change(unmerge(&copy));
    assert_eq!(people(&avery), std::slice::from_ref(&avery));
    assert_eq!(people(&copy), std::slice::from_ref(&copy));

    album.family.change(archive("photo", &link, 1, true));
    assert_eq!(album.page(&copy, false, 0).total, 0);
    assert_eq!(album.page(&copy, true, 0).photos[0].revision, 2);
    album.family.change(archive("photo", &link, 2, false));
    album.family.change(archive("photo", &link, 3, true));
    // Choosing a removed photo again restores its link.
    assert_eq!(album.link(&copy, &two), link);
    assert_eq!(people(&copy), [copy]);
}

#[test]
fn long_lists_are_paged_and_snapshots_keep_links() {
    let album = Album::new();
    let avery = album.family.person("Avery");
    for number in 0..65 {
        let file = album.file(&format!("Pictures/{number:03}.jpg"), "x");
        album.link(&avery, &file);
    }
    let first = album.page(&avery, false, 0);
    let rest = album.page(&avery, false, first.photos.len());
    assert_eq!((first.total, first.photos.len()), (65, 60));
    assert_eq!((rest.total, rest.photos.len()), (65, 5));
    assert!(rest.photos[4].path.ends_with("064.jpg"));

    let copy = album.at("copy.sqlite");
    album.family.with(|store| store.backup(&copy)).unwrap();
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.restore(&copy, None).unwrap();
    assert_eq!(store.query(dump).unwrap().value, album.family.dump());
    // Without the folder, a restored link is kept and shown as unresolved.
    let page = store
        .photos(
            || fixture.exclusions(),
            &album.family.dataset,
            &Owner::Person(avery),
            false,
            0,
        )
        .unwrap()
        .value;
    assert!(page
        .photos
        .iter()
        .all(|photo| photo.state == State::FolderRemoved));
}

#[test]
fn version_three_trees_gain_photo_links() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    fs::create_dir(&root).unwrap();
    let old = Connection::open(store.path()).unwrap();
    for step in [include_str!("schema.sql"), ARCHIVE_PERSONS, PROFILES] {
        old.execute_batch(step).unwrap();
    }
    old.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    old.pragma_update(None, "user_version", 3).unwrap();
    old.execute_batch(
        "INSERT INTO family_owner VALUES(1,'one');
         INSERT INTO datasets VALUES('original','Original');
         INSERT INTO persons(dataset_id,id,display_name) VALUES('original','kept-id','Avery');",
    )
    .unwrap();
    drop(old);
    let page = store
        .photos(
            || fixture.exclusions(),
            "original",
            &Owner::Person("kept-id".into()),
            false,
            0,
        )
        .unwrap();
    assert_eq!(page.value.total, 0);
    let fresh = Family::new();
    let structure = |db: &Connection| schema(db);
    assert_eq!(
        store.query(structure).unwrap().value,
        fresh.with(|store| store.query(structure)).unwrap().value
    );
}

#[test]
fn a_portrait_is_a_linked_photo_that_survives_merges_and_removals() {
    let album = Album::new();
    let [avery, copy, casey] = ["Avery", "A.", "Casey"].map(|name| album.family.person(name));
    let one = album.file("Pictures/one.jpg", "first");
    let two = album.file("Pictures/Trips/two.jpg", "second");
    let own = album.link(&avery, &one);
    let other = album.link(&copy, &two);
    let set = |person: &str, photo: Option<&str>| serde_json::json!({"change":"portrait","person":person,"photo":photo});
    // A photo of someone else is not a portrait of this person.
    album.family.refused(set(&avery, Some(&other)));
    album.family.refused(set(&avery, Some("unknown")));
    album.family.refused(set("unknown", None));
    album.family.change(set(&copy, Some(&other)));
    let shown = |album: &Album| {
        let found = album.portraits(&[&avery, &copy, &casey]);
        let found = found.into_iter();
        found
            .map(|one| (one.person, one.photo.id))
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(&album), [(copy.clone(), other.clone())]);
    assert_eq!(album.portraits(&[&avery]), []);

    // A merge brings the portrait along until the kept person has a choice of their own.
    album.family.change(merge(&copy, &avery));
    assert_eq!(shown(&album), [(avery.clone(), other.clone())]);
    album.family.change(set(&avery, None));
    assert_eq!(shown(&album), []);
    album.family.change(set(&avery, Some(&other)));
    album.family.change(set(&avery, Some(&own)));
    assert_eq!(shown(&album), [(avery.clone(), own.clone())]);
    album.family.change(unmerge(&copy));
    assert_eq!(shown(&album).len(), 2);

    album.family.change(archive("photo", &own, 1, true));
    assert_eq!(shown(&album), [(copy.clone(), other.clone())]);
    album.family.change(archive("photo", &own, 2, false));
    let found = album.portraits(&[&avery]);
    assert_eq!(
        (found[0].photo.state, found[0].photo.path.as_str()),
        (State::Available, one.as_str())
    );
    album.file("Pictures/one.jpg", "different content");
    assert_eq!(album.portraits(&[&avery])[0].photo.state, State::Changed);
    album.exclude("Pictures");
    assert_eq!(album.portraits(&[&avery])[0].photo.state, State::Excluded);
}

#[test]
fn version_five_trees_gain_portraits() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    fs::create_dir(&root).unwrap();
    let old = Connection::open(store.path()).unwrap();
    for step in [
        include_str!("schema.sql"),
        ARCHIVE_PERSONS,
        PROFILES,
        PHOTOS,
        EVENTS,
    ] {
        old.execute_batch(step).unwrap();
    }
    old.pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    old.pragma_update(None, "user_version", 5).unwrap();
    old.execute_batch(
        "INSERT INTO family_owner VALUES(1,'one');
         INSERT INTO datasets VALUES('original','Original');
         INSERT INTO persons(dataset_id,id,display_name) VALUES('original','kept-id','Avery');
         INSERT INTO photo_links(dataset_id,id,person_id,folder,path,version)
           VALUES('original','kept-link','kept-id','C:/Gone','a.jpg','source-v1:1:2:3:a');",
    )
    .unwrap();
    drop(old);
    let change = serde_json::json!({"change":"portrait","person":"kept-id","photo":"kept-link"});
    store
        .change("original", &serde_json::from_value(change).unwrap())
        .unwrap();
    let found = store
        .portraits(|| fixture.exclusions(), "original", &["kept-id".into()])
        .unwrap();
    assert_eq!(found.value[0].photo.state, State::FolderRemoved);
    let fresh = Family::new();
    let structure = |db: &Connection| schema(db);
    assert_eq!(
        store.query(structure).unwrap().value,
        fresh.with(|store| store.query(structure)).unwrap().value
    );
}

#[test]
fn links_follow_a_moved_folder_only_to_the_same_content() {
    let album = Album::new();
    let [avery, casey] = ["Avery", "Casey"].map(|name| album.family.person(name));
    fs::create_dir_all(album.at("Pictures/Trips/2019")).unwrap();
    let one = album.file("Pictures/Trips/2019/one.jpg", "first");
    let two = album.file("Pictures/Trips/two.jpg", "second");
    let edited = album.file("Pictures/Trips/edited.jpg", "before");
    let lost = album.file("Pictures/Trips/lost.jpg", "lost");
    let stays = album.file("Pictures/stays.jpg", "stays");
    let portrait = album.link(&avery, &one);
    for file in [&two, &edited, &lost, &stays] {
        album.link(&avery, file);
    }
    album.link(&casey, &one);
    let chosen = serde_json::json!({"change":"portrait","person":avery,"photo":portrait});
    album.family.change(chosen);

    fs::rename(album.at("Pictures/Trips"), album.at("More/Trips")).unwrap();
    // The same size, so only the content tells them apart.
    album.file("More/Trips/edited.jpg", "after!");
    fs::remove_file(album.at("More/Trips/lost.jpg")).unwrap();
    let dataset = album.family.dataset.clone();
    let to = album.text("More/Trips/2019");
    let before = album.family.dump();
    // Outside the workspace, not a folder, excluded, or another family.
    fs::create_dir(album.at("Elsewhere")).unwrap();
    for wrong in ["Elsewhere", "More/Trips/two.jpg", "More/none"] {
        assert!(album.relink(&dataset, &one, &album.text(wrong)).is_err());
    }
    album.exclude("More");
    assert!(album.relink(&dataset, &one, &to).is_err());
    album.include_all();
    let nothing = Moved {
        moved: 0,
        not_found: 0,
        kept: 0,
    };
    assert_eq!(album.relink("another", &one, &to).unwrap(), nothing);
    assert_eq!(album.family.dump(), before);

    // Choosing the new 2019 folder also finds its neighbours in Trips.
    assert_eq!(
        album.relink(&dataset, &one, &to).unwrap(),
        Moved {
            moved: 3,
            not_found: 1,
            kept: 1
        }
    );
    assert_eq!(album.states(&casey), [State::Available]);
    let states = album.states(&avery);
    let count = |state| states.iter().filter(|one| **one == state).count();
    assert_eq!((count(State::Available), count(State::Missing)), (3, 2));
    let shown = album.portraits(&[&avery]);
    assert_eq!(shown[0].photo.id, portrait);
    assert_eq!(shown[0].photo.path, album.text("More/Trips/2019/one.jpg"));
    assert_eq!(shown[0].photo.state, State::Available);
    assert_eq!(
        fs::read_to_string(album.at("More/Trips/edited.jpg")).unwrap(),
        "after!"
    );
}

#[test]
fn a_moved_link_does_not_replace_one_that_is_already_there() {
    let album = Album::new();
    let avery = album.family.person("Avery");
    let old = album.file("Pictures/Trips/one.jpg", "same");
    album.link(&avery, &old);
    let new = album.file("More/one.jpg", "same");
    album.link(&avery, &new);
    fs::remove_file(&old).unwrap();
    let before = album.family.dump();
    let result = album.relink(&album.family.dataset, &old, &album.text("More"));
    assert_eq!(
        result.unwrap(),
        Moved {
            moved: 0,
            not_found: 0,
            kept: 1
        }
    );
    assert_eq!(album.family.dump(), before);
}

#[test]
fn a_file_names_the_family_members_confirmed_in_it() {
    let album = Album::new();
    let [avery, copy, casey] = ["Avery", "A.", "Casey"].map(|name| album.family.person(name));
    let one = album.file("Pictures/Trips/One.jpg", "first");
    let two = album.file("More/two.jpg", "second");
    let link = album.link(&avery, &one);
    album.link(&copy, &one);
    album.link(&casey, &two);
    let shown = |album: &Album, file: &str| -> Vec<String> {
        let found: Vec<Shown> = album
            .family
            .with(|store| store.people_in(|| album.family.fixture.exclusions(), file))
            .unwrap()
            .value;
        assert!(found.iter().all(|one| one.dataset == album.family.dataset));
        found.into_iter().map(|one| one.name).collect()
    };
    assert_eq!(shown(&album, &one), ["A.", "Avery"]);
    assert_eq!(shown(&album, &two), ["Casey"]);
    // Merged people are one person, and a removed link or person is not named.
    album.family.change(merge(&copy, &avery));
    assert_eq!(shown(&album, &one), ["Avery"]);
    album.family.change(unmerge(&copy));
    album.family.change(archive("photo", &link, 1, true));
    assert_eq!(shown(&album, &one), ["A."]);
    album.family.change(archive("person", &casey, 1, true));
    assert_eq!(shown(&album, &two), [""; 0]);
    // An inner folder added later is the same file.
    album.folders(&["Pictures", "Pictures/Trips"]);
    assert_eq!(shown(&album, &one), ["A."]);
    // A replaced, excluded or outside file names nobody.
    album.exclude("Pictures/Trips");
    assert_eq!(shown(&album, &one), [""; 0]);
    album.include_all();
    album.file("Pictures/Trips/One.jpg", "something else");
    assert_eq!(shown(&album, &one), [""; 0]);
    assert_eq!(shown(&album, &two), [""; 0]);
}

#[test]
fn a_workspace_without_a_tree_names_nobody() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    assert_eq!(
        store
            .people_in(|| fixture.exclusions(), "C:/any.jpg")
            .unwrap()
            .value,
        []
    );
    // Looking does not create one.
    assert!(!root.exists());
}
