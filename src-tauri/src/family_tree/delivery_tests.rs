//! What the app must be able to rely on before it opens Family Tree: requests of one page
//! do not disturb each other, and an answer about files belongs to the workspace of now.
use super::{
    photo_tests::Album,
    photos::{resolve, Exclusions, Moved, Owner, Scope, State},
    store::Store,
    store_tests::{exclude, include_all, Fixture},
    tests::switch,
    *,
};
use std::fs;

type Folders = Result<Exclusions, String>;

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
            &|| family.fixture.exclusions(),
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
        family.fixture.exclusions()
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
                family.fixture.exclusions()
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

#[test]
fn a_folder_excluded_by_another_app_process_withholds_answers_and_saves() {
    let album = Album::new();
    let family = &album.family;
    let avery = family.person("Avery");
    let file = album.file("Pictures/one.jpg", "one");
    let link = album.link(&avery, &file);
    family.change(serde_json::json!({"change":"portrait","person":avery,"photo":link}));
    let (before, folder) = (family.dump(), album.text("More"));
    let ask = |excluded: &dyn Fn() -> Folders| {
        family.with(|store| file_requests(store, &family.dataset, &avery, &file, &folder, excluded))
    };
    let reads = std::cell::Cell::new(0);
    // The request has read the folders. A real second process then excludes one.
    let late = ask(&|| {
        reads.set(reads.get() + 1);
        album.include_all();
        let seen = family.fixture.exclusions();
        let done = family.fixture.spawn("exclude").wait_with_output().unwrap();
        assert!(done.status.success(), "{done:?}");
        seen
    });
    let wrong: Vec<_> = late
        .into_iter()
        .filter(|(_, answer)| *answer != Err(Code::WorkspaceChanged))
        .collect();
    assert_eq!(wrong, []);
    // Each request was made once. Nothing repeated it.
    assert_eq!(reads.get(), 5);
    assert_eq!(family.dump(), before);

    // The next request sees the exclusion, and nothing stays locked.
    let owner = Owner::Person(avery.clone());
    let page = || album.page_of(&owner, false, 0).photos[0].state;
    assert_eq!(page(), State::Excluded);
    album.include_all();
    assert_eq!(page(), State::Available);
}

#[test]
fn links_do_not_follow_a_move_into_a_folder_that_was_just_excluded() {
    let album = Album::new();
    let family = &album.family;
    let avery = family.person("Avery");
    let old = album.file("Pictures/one.jpg", "same");
    album.link(&avery, &old);
    fs::rename(&old, album.at("More/one.jpg")).unwrap();
    let (before, to) = (family.dump(), album.text("More"));
    let late = family.with(|store| {
        store.relink_photos(
            || {
                let seen = family.fixture.exclusions();
                album.exclude("More");
                seen
            },
            &family.dataset,
            &old,
            &to,
        )
    });
    assert_eq!(late.unwrap_err().code, Code::WorkspaceChanged);
    assert_eq!(family.dump(), before);
    album.include_all();
    let moved = album.relink(&family.dataset, &old, &to).unwrap();
    assert_eq!(
        moved,
        Moved {
            moved: 1,
            not_found: 0,
            kept: 0
        }
    );
}

#[test]
fn indexing_and_other_workspaces_do_not_refuse_requests_about_files() {
    let album = Album::new();
    let family = &album.family;
    let avery = family.person("Avery");
    let file = album.file("Pictures/one.jpg", "one");
    let (folder, other) = (album.text("More"), family.fixture.queue());
    let answers = family.with(|store| {
        file_requests(store, &family.dataset, &avery, &file, &folder, &|| {
            let seen = family.fixture.exclusions();
            exclude(&other, "two", &album.text("Pictures"));
            other
                .execute_batch(
                    "INSERT OR REPLACE INTO jobs(workspace,root,path,service) VALUES('one','r','p','ocr')",
                )
                .unwrap();
            seen
        })
    });
    let wrong: Vec<_> = answers.into_iter().filter(|(_, it)| it.is_err()).collect();
    assert_eq!(wrong, []);
}

#[test]
fn a_folder_cannot_be_excluded_between_the_last_check_and_the_save() {
    let fixture = Fixture::new();
    let other = fixture.queue();
    other
        .busy_timeout(std::time::Duration::from_millis(50))
        .unwrap();
    let add = || other.execute("INSERT INTO exclusions VALUES('one','C:/Late')", []);
    let seen = fixture.exclusions().unwrap();
    let held = seen.hold().unwrap();
    assert_eq!(Error::from(add().unwrap_err()), Error::BUSY);
    drop(held);
    add().unwrap();
    assert_eq!(seen.hold().map(drop), Err(Error::CHANGED));
    assert_eq!(seen.check(), Err(Error::CHANGED));
    // Neither refusal keeps the lock.
    include_all(&other);
    assert_eq!(seen.check(), Ok(()));
}

#[test]
fn a_save_that_meets_an_unfinished_exclusion_is_refused() {
    let album = Album::new();
    let family = &album.family;
    let avery = family.person("Avery");
    let file = album.file("Pictures/one.jpg", "one");
    let (before, other) = (family.dump(), family.fixture.queue());
    let late = family.with(|store| {
        store.link_photo(
            || {
                let queue = family.fixture.queue();
                queue
                    .busy_timeout(std::time::Duration::from_millis(50))
                    .unwrap();
                let seen = Exclusions::read(queue, "one");
                other.execute_batch("BEGIN IMMEDIATE").unwrap();
                exclude(&other, "one", &album.text("Pictures"));
                seen
            },
            &family.dataset,
            &Owner::Person(avery.clone()),
            &file,
        )
    });
    assert_eq!(late.unwrap_err().code, Code::Busy);
    other.execute_batch("COMMIT").unwrap();
    assert_eq!(family.dump(), before);
}

/// Another name for a folder, as a drive or folder link that can get another target.
#[cfg(windows)]
fn junction(name: &std::path::Path, target: &std::path::Path) {
    let _ = fs::remove_dir(name);
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([name, target])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
}

#[test]
fn an_excluded_folder_that_returns_during_a_request_stays_private() {
    let album = Album::new();
    let family = &album.family;
    let avery = family.person("Avery");
    let file = album.file("Pictures/one.jpg", "one");
    let link = album.link(&avery, &file);
    family.change(serde_json::json!({"change":"portrait","person":avery,"photo":link}));
    let (before, folder) = (family.dump(), album.text("More"));
    let away = |name: &str| (album.at(name), album.at(&format!("{name} offline")));
    let drives = [away("Pictures"), away("More")];
    // The folders are away when the request starts, and back before it looks at a file.
    let ask = || {
        family.with(|store| {
            file_requests(store, &family.dataset, &avery, &file, &folder, &|| {
                for (here, gone) in &drives {
                    fs::rename(here, gone).unwrap();
                }
                let seen = family.fixture.exclusions();
                for (here, gone) in &drives {
                    fs::rename(gone, here).unwrap();
                }
                seen
            })
        })
    };
    album.exclude("Pictures");
    album.exclude("More");
    assert_eq!(
        ask(),
        [
            ("photos", Err(Code::WorkspaceChanged)),
            ("portraits", Err(Code::WorkspaceChanged)),
            ("people_in", Err(Code::WorkspaceChanged)),
            // Refused by name already: the chosen file or folder is an excluded one.
            ("link", Err(Code::InvalidRecord)),
            ("relink", Err(Code::InvalidRecord)),
        ]
    );
    assert_eq!(family.dump(), before);
    let owner = Owner::Person(avery.clone());
    assert_eq!(
        album.page_of(&owner, false, 0).photos[0].state,
        State::Excluded
    );
    // A returning folder that is not excluded refuses nothing.
    album.include_all();
    let wrong: Vec<_> = ask().into_iter().filter(|(_, it)| it.is_err()).collect();
    assert_eq!(wrong, []);
}

#[test]
fn a_file_is_excluded_by_name_when_its_folder_could_not_be_found_at_first() {
    let album = Album::new();
    let avery = album.family.person("Avery");
    let file = album.file("Pictures/one.jpg", "one");
    album.link(&avery, &file);
    let mut found = album.page_of(&Owner::Person(avery), false, 0).photos;
    assert_eq!(found[0].state, State::Available);
    album.exclude("Pictures");
    let (here, gone) = (album.at("Pictures"), album.at("Offline"));
    fs::rename(&here, &gone).unwrap();
    let seen = album.family.fixture.exclusions().unwrap();
    fs::rename(&gone, &here).unwrap();
    // Even if the folder left again before the last check, its file was not shown.
    let scope = Scope::new(vec![album.text("Pictures")], seen);
    resolve(&mut found, &scope);
    assert_eq!(found[0].state, State::Excluded);
}

#[cfg(windows)]
#[test]
fn an_excluded_folder_that_leads_elsewhere_during_a_request_refuses_it() {
    let album = Album::new();
    let family = &album.family;
    let avery = family.person("Avery");
    let file = album.file("Pictures/one.jpg", "one");
    let link = album.link(&avery, &file);
    family.change(serde_json::json!({"change":"portrait","person":avery,"photo":link}));
    let (before, folder) = (family.dump(), album.text("More"));
    let (private, elsewhere) = (album.at("Private"), album.at("Elsewhere"));
    fs::create_dir(&elsewhere).unwrap();
    album.exclude("Private");
    // The excluded folder is another name for the one with the photo, or its parent.
    for first in [None, Some(&elsewhere)] {
        for then in [album.at("Pictures"), family.fixture.0.clone()] {
            let late = family.with(|store| {
                file_requests(store, &family.dataset, &avery, &file, &folder, &|| {
                    let _ = fs::remove_dir(&private);
                    if let Some(first) = first {
                        junction(&private, first);
                    }
                    let seen = family.fixture.exclusions();
                    junction(&private, &then);
                    seen
                })
            });
            let wrong: Vec<_> = late
                .into_iter()
                .filter(|(_, answer)| *answer != Err(Code::WorkspaceChanged))
                .collect();
            assert_eq!(wrong, [], "{first:?} {then:?}");
        }
    }
    assert_eq!(family.dump(), before);

    // One that stays where it is, or stays away, refuses nothing.
    for last in [Some(&elsewhere), None] {
        let _ = fs::remove_dir(&private);
        if let Some(last) = last {
            junction(&private, last);
        }
        let answers = family.with(|store| {
            file_requests(store, &family.dataset, &avery, &file, &folder, &|| {
                family.fixture.exclusions()
            })
        });
        let wrong: Vec<_> = answers.into_iter().filter(|(_, it)| it.is_err()).collect();
        assert_eq!(wrong, [], "{last:?}");
    }
}

#[cfg(windows)]
#[test]
fn links_do_not_follow_a_move_into_a_folder_that_just_became_excluded() {
    let album = Album::new();
    let family = &album.family;
    let avery = family.person("Avery");
    let old = album.file("Pictures/one.jpg", "same");
    album.link(&avery, &old);
    fs::rename(&old, album.at("More/one.jpg")).unwrap();
    let (before, to, private) = (family.dump(), album.text("More"), album.at("Private"));
    album.exclude("Private");
    let late = family.with(|store| {
        store.relink_photos(
            || {
                let seen = family.fixture.exclusions();
                junction(&private, &album.at("More"));
                seen
            },
            &family.dataset,
            &old,
            &to,
        )
    });
    assert_eq!(late.unwrap_err().code, Code::WorkspaceChanged);
    assert_eq!(family.dump(), before);
    fs::remove_dir(&private).unwrap();
    let moved = album.relink(&family.dataset, &old, &to).unwrap();
    assert_eq!((moved.moved, moved.not_found, moved.kept), (1, 0, 0));
}
