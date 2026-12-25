//! What the app must be able to rely on before it opens Family Tree: requests of one page
//! do not disturb each other, and an answer about files belongs to the workspace of now.
use super::{
    photo_tests::Album,
    photos::{Owner, State},
    store::Store,
    store_tests::Fixture,
    tests::switch,
    *,
};
use std::fs;

type Folders = Result<Vec<String>, String>;

/// Every request that looks at library files. The answers are only compared by their code.
fn file_requests(
    store: &Store<'_>,
    dataset: &str,
    person: &str,
    file: &str,
    folder: &str,
    excluded: &dyn Fn() -> Folders,
) -> Vec<(&'static str, Result<(), Code>)> {
    let owner = Owner::Person(person.into());
    let code = |error: Error| error.code;
    vec![
        (
            "photos",
            store
                .photos(excluded, dataset, &owner, false, 0)
                .map(drop)
                .map_err(code),
        ),
        (
            "portraits",
            store
                .portraits(excluded, dataset, &[person.into()])
                .map(drop)
                .map_err(code),
        ),
        (
            "people_in",
            store.people_in(excluded, file).map(drop).map_err(code),
        ),
        (
            "link",
            store
                .link_photo(excluded, dataset, &owner, file)
                .map(drop)
                .map_err(code),
        ),
        (
            "relink",
            store
                .relink_photos(excluded, dataset, file, folder)
                .map(drop)
                .map_err(code),
        ),
    ]
}

#[test]
fn requests_that_overlap_do_not_refuse_each_other() {
    let fixture = Fixture::new();
    let (settings, root) = (fixture.settings(), fixture.root());
    let store = Store::new(&root, &settings, "one");
    store.create().unwrap();
    store.add_dataset("Fictional").unwrap();
    // The page asks for the graph and the sources together. Each command opens the settings.
    let first = store.query(|_| {
        let second = fixture.settings();
        let other = Store::new(&root, &second, "one");
        assert!(other.status().unwrap().value);
        assert!(other.query(|_| Ok(true)).unwrap().value);
        Ok(true)
    });
    assert!(first.unwrap().value);
}

#[test]
fn family_tree_requests_never_change_the_saved_settings() {
    let album = Album::new();
    let (family, watch) = (&album.family, album.family.fixture.settings());
    let version = || settings_version(&watch).unwrap();
    let rows = || -> Vec<(String, String)> {
        watch
            .prepare("SELECT key,value FROM user_data UNION ALL SELECT key,value FROM user_data_history ORDER BY 1,2")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let (before, saved) = (version(), rows());
    let avery = family.person("Avery");
    let file = album.file("Pictures/one.jpg", "one");
    album.link(&avery, &file);
    let backup = family.fixture.0.join("backup.sqlite");
    family.with(|store| {
        store.status().unwrap();
        store.create().unwrap();
        store.backup(&backup).unwrap();
        fs::remove_file(store.path()).unwrap();
        store.restore(&backup, None).unwrap();
        for (name, answer) in file_requests(
            store,
            &family.dataset,
            &avery,
            &file,
            album.at("More").to_str().unwrap(),
            &|| Ok(Vec::new()),
        ) {
            assert_eq!(answer, Ok(()), "{name}");
        }
    });
    assert_eq!(version(), before);
    assert_eq!(rows(), saved);
}

#[test]
fn answers_about_files_are_withheld_when_the_workspace_changes_meanwhile() {
    let album = Album::new();
    let (family, other) = (&album.family, album.family.fixture.settings());
    let avery = family.person("Avery");
    let file = album.file("Pictures/one.jpg", "one");
    let link = album.link(&avery, &file);
    family.change(serde_json::json!({"change":"portrait","person":avery,"photo":link}));
    let before = family.dump();
    let folder = album.at("More");
    let ask = |excluded: &dyn Fn() -> Folders| {
        family.with(|store| {
            file_requests(
                store,
                &family.dataset,
                &avery,
                &file,
                folder.to_str().unwrap(),
                excluded,
            )
        })
    };
    // The excluded folders are read before the files, so this is while files are checked.
    let late = ask(&|| {
        switch(&other, "two");
        switch(&other, "one");
        Ok(Vec::new())
    });
    let wrong: Vec<_> = late
        .into_iter()
        .filter(|(_, answer)| *answer != Err(Code::WorkspaceChanged))
        .collect();
    assert_eq!(wrong, []);

    // A folder that leaves the workspace meanwhile counts as well.
    let shown = family.with(|store| {
        store.photos(
            || {
                other
                    .execute(
                        "UPDATE user_data SET value='[{\"id\":\"one\"},{\"id\":\"two\"}]'
                         WHERE key='openphoto.workspaces'",
                        [],
                    )
                    .unwrap();
                Ok(Vec::new())
            },
            &family.dataset,
            &Owner::Person(avery.clone()),
            false,
            0,
        )
    });
    assert_eq!(shown.unwrap_err().code, Code::WorkspaceChanged);
    album.folders(&["Pictures", "More"]);
    assert_eq!(family.dump(), before);
    let owner = Owner::Person(avery.clone());
    let now = album.page_of(&owner, false, 0).photos;
    assert_eq!(now[0].state, State::Available);
}

#[test]
fn a_request_for_another_workspace_never_reads_its_excluded_folders() {
    let album = Album::new();
    let family = &album.family;
    let avery = family.person("Avery");
    let file = album.file("Pictures/one.jpg", "one");
    let folder = album.at("More");
    switch(&family.settings, "two");
    let answers = family.with(|store| {
        file_requests(
            store,
            &family.dataset,
            &avery,
            &file,
            folder.to_str().unwrap(),
            &|| Err("The index could not be opened".into()),
        )
    });
    let wrong: Vec<_> = answers
        .into_iter()
        .filter(|(_, answer)| *answer != Err(Code::WorkspaceChanged))
        .collect();
    assert_eq!(wrong, []);
}
