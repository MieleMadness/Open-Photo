//! Window commands for the genealogy store. They are not registered in `lib.rs`.
//!
//! The view names the workspace it is showing. Every reply, including a failure,
//! repeats that ID so the view can drop one that arrives after a switch.
use super::{
    error::{Code, Error},
    events::{self, Event, Places, Timeline},
    gedcom_export::Exported,
    gedcom_import::Preview,
    graph::{graph, Graph},
    photos::{self, Exclusions, Moved, Owner, Photos, Portrait, Shown},
    profiles::{self, Change, Dataset, People, Profile, Source},
    snapshot::Review,
    store::{default_root, Delivery, Store},
};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use tauri::Manager;

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Failure {
    pub(super) workspace: String,
    pub(super) code: Code,
    pub(super) message: &'static str,
}

pub type Reply<T> = Result<Delivery<T>, Failure>;

fn live() -> Result<(PathBuf, Connection), Error> {
    Ok((default_root()?, crate::user_data::database()?))
}

fn excluded(workspace: &str) -> Result<Exclusions, String> {
    Exclusions::read(crate::ai_index::db()?, workspace)
}

/// Run one store operation on a blocking worker. The settings connection opens
/// there, after any queueing, so admission sees the workspace saved at that time.
pub(super) async fn deliver<T: Send + 'static>(
    workspace: String,
    locate: impl FnOnce() -> Result<(PathBuf, Connection), Error> + Send + 'static,
    work: impl FnOnce(&Store<'_>) -> Result<Delivery<T>, Error> + Send + 'static,
) -> Reply<T> {
    let requested = workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (root, settings) = locate()?;
        let store = Store::new(&root, &settings, &requested);
        work(&store)
    })
    .await
    .unwrap_or(Err(Error::FAILED))
    .map_err(|Error { code, message }| Failure {
        workspace,
        code,
        message,
    })
}

/// A relative path would depend on the app's current folder.
pub(super) fn absolute(path: &str, refusal: Error) -> Result<&Path, Error> {
    Some(Path::new(path))
        .filter(|path| path.is_absolute())
        .ok_or(refusal)
}

/// Whether this workspace has a readable tree. Looking creates nothing.
#[tauri::command]
pub async fn family_tree_status(workspace: String) -> Reply<bool> {
    deliver(workspace, live, |store| store.status()).await
}

#[tauri::command]
pub async fn family_tree_create(workspace: String) -> Reply<()> {
    deliver(workspace, live, |store| store.create()).await
}

#[tauri::command]
pub async fn family_tree_add_dataset(workspace: String, name: String) -> Reply<String> {
    deliver(workspace, live, move |store| store.add_dataset(&name)).await
}

#[tauri::command]
pub async fn family_tree_add_person(
    workspace: String,
    dataset: String,
    name: String,
) -> Reply<String> {
    deliver(workspace, live, move |store| {
        store.add_person(&dataset, &name)
    })
    .await
}

#[tauri::command]
pub async fn family_tree_datasets(workspace: String) -> Reply<Vec<Dataset>> {
    deliver(workspace, live, |store| store.query(profiles::datasets)).await
}

/// One page of people by name. `text` narrows it, and `offset` continues it.
#[tauri::command]
pub async fn family_tree_people(
    workspace: String,
    dataset: String,
    text: String,
    archived: bool,
    offset: usize,
) -> Reply<People> {
    deliver(workspace, live, move |store| {
        store.query(|db| profiles::people(db, &dataset, &text, archived, offset))
    })
    .await
}

/// `null` when this dataset has no such person.
#[tauri::command]
pub async fn family_tree_profile(
    workspace: String,
    dataset: String,
    person: String,
) -> Reply<Option<Profile>> {
    deliver(workspace, live, move |store| {
        store.query(|db| profiles::profile(db, &dataset, &person))
    })
    .await
}

/// Everyone who is shown, with their links, for drawing a tree.
#[tauri::command]
pub async fn family_tree_graph(workspace: String, dataset: String) -> Reply<Graph> {
    deliver(workspace, live, move |store| {
        store.query(|db| graph(db, &dataset))
    })
    .await
}

#[tauri::command]
pub async fn family_tree_sources(workspace: String, dataset: String) -> Reply<Vec<Source>> {
    deliver(workspace, live, move |store| {
        store.query(|db| profiles::sources(db, &dataset))
    })
    .await
}

/// Events, facts and partnerships by date. Without `person` it covers the family.
#[tauri::command]
pub async fn family_tree_timeline(
    workspace: String,
    dataset: String,
    person: Option<String>,
    archived: bool,
    offset: usize,
) -> Reply<Timeline> {
    deliver(workspace, live, move |store| {
        store.query(|db| events::timeline(db, &dataset, person.as_deref(), archived, offset))
    })
    .await
}

#[tauri::command]
pub async fn family_tree_places(workspace: String, dataset: String) -> Reply<Places> {
    deliver(workspace, live, move |store| {
        store.query(|db| events::places(db, &dataset))
    })
    .await
}

/// `null` when this dataset has no such event.
#[tauri::command]
pub async fn family_tree_event(
    workspace: String,
    dataset: String,
    event: String,
) -> Reply<Option<Event>> {
    deliver(workspace, live, move |store| {
        store.query(|db| events::event(db, &dataset, &event))
    })
    .await
}

/// One page of the photos and videos linked to a person or an event. Looking
/// changes no link.
#[tauri::command]
pub async fn family_tree_photos(
    workspace: String,
    dataset: String,
    owner: Owner,
    archived: bool,
    offset: usize,
) -> Reply<Photos> {
    let requested = workspace.clone();
    deliver(workspace, live, move |store| {
        store.photos(|| excluded(&requested), &dataset, &owner, archived, offset)
    })
    .await
}

/// The portraits of the people in one drawing. Whoever has none is not in the answer.
#[tauri::command]
pub async fn family_tree_portraits(
    workspace: String,
    dataset: String,
    people: Vec<String>,
) -> Reply<Vec<Portrait>> {
    let requested = workspace.clone();
    deliver(workspace, live, move |store| {
        store.portraits(|| excluded(&requested), &dataset, &people)
    })
    .await
}

/// Family members linked to one library file, for File Details.
#[tauri::command]
pub async fn family_tree_photo_people(
    workspace: String,
    root: String,
    path: String,
) -> Reply<Vec<Shown>> {
    let requested = workspace.clone();
    deliver(workspace, live, move |store| {
        let file = std::path::Path::new(&root).join(&path);
        store.people_in(|| excluded(&requested), &file.to_string_lossy())
    })
    .await
}

const PREVIEW_EDGE: u32 = 320;

fn extension(path: &str) -> String {
    let extension = Path::new(path).extension().and_then(|it| it.to_str());
    extension.unwrap_or_default().to_ascii_lowercase()
}

fn is_video(path: &str) -> bool {
    matches!(
        extension(path).as_str(),
        "mov" | "mp4" | "m4v" | "avi" | "mkv" | "webm"
    )
}

/// The Library's own previews, for exactly this version of the file.
pub(super) fn render(
    engine: Option<&Path>,
    root: &str,
    file: &str,
    version: &str,
) -> Result<String, String> {
    if is_video(file) {
        let engine = engine.ok_or("The video tools are unavailable")?;
        return crate::video_poster::frame_at(
            engine,
            root,
            file,
            PREVIEW_EDGE,
            None,
            Some(version),
        );
    }
    let (root, path, version) = (root.into(), file.into(), Some(version.into()));
    match extension(file).as_str() {
        "heic" | "heif" => crate::read_iphone_media_sync(root, path, version),
        _ => crate::preview_image_sync(root, path, PREVIEW_EDGE, version),
    }
}

/// Show one file that an answer named. The general preview commands know neither the
/// workspace nor its excluded folders, so this page must not use them. `version` is the
/// confirmed one of a link. Without it, the answer says which content was shown.
#[tauri::command]
pub async fn family_tree_preview(
    app: tauri::AppHandle,
    workspace: String,
    folder: String,
    path: String,
    version: Option<String>,
) -> Reply<photos::Preview> {
    let (mut engine, mut turn) = (None, None);
    if is_video(&path) {
        // Wait here, so that the checks belong to the time when the file is read.
        let videos = app.state::<crate::video_poster::PosterJobs>();
        turn = videos.library.clone().acquire_owned().await.ok();
        engine = crate::video_engine::directory(&app).ok();
    }
    let requested = workspace.clone();
    deliver(workspace, live, move |store| {
        let _turn = turn;
        store.preview(
            || excluded(&requested),
            &folder,
            &path,
            version.as_deref(),
            |root, file, version| render(engine.as_deref(), root, file, version),
        )
    })
    .await
}

/// Link one chosen file, or confirm its current content for an existing link. `shown` is
/// the version from the preview, when someone judged by that.
#[tauri::command]
pub async fn family_tree_link_photo(
    workspace: String,
    dataset: String,
    owner: Owner,
    file: String,
    shown: Option<String>,
) -> Reply<String> {
    let requested = workspace.clone();
    deliver(workspace, live, move |store| {
        store.link_photo(
            || excluded(&requested),
            &dataset,
            &owner,
            &file,
            shown.as_deref(),
        )
    })
    .await
}

/// Follow a moved folder. `file` is a linked file and `to` the folder it is in now.
#[tauri::command]
pub async fn family_tree_relink_photos(
    workspace: String,
    dataset: String,
    file: String,
    to: String,
) -> Reply<Moved> {
    let requested = workspace.clone();
    deliver(workspace, live, move |store| {
        store.relink_photos(|| excluded(&requested), &dataset, &file, &to)
    })
    .await
}

/// Add, edit, archive, merge or undo a merge. The answer is the record's ID.
#[tauri::command]
pub async fn family_tree_change(
    workspace: String,
    dataset: String,
    change: Change,
) -> Reply<String> {
    deliver(workspace, live, move |store| {
        store.change(&dataset, &change)
    })
    .await
}

/// What a GEDCOM file holds and what could not be kept. Nothing is saved.
#[tauri::command]
pub async fn family_tree_gedcom_preview(workspace: String, source: String) -> Reply<Preview> {
    deliver(workspace, live, move |store| {
        store.preview_gedcom(absolute(&source, super::gedcom::UNREADABLE)?)
    })
    .await
}

/// Save a previewed file as a new family. The answer is the family's ID.
#[tauri::command]
pub async fn family_tree_gedcom_import(
    workspace: String,
    source: String,
    fingerprint: String,
    name: String,
) -> Reply<String> {
    deliver(workspace, live, move |store| {
        let source = absolute(&source, super::gedcom::UNREADABLE)?;
        store.import_gedcom(source, &fingerprint, &name)
    })
    .await
}

#[tauri::command]
pub async fn family_tree_gedcom_export(
    workspace: String,
    dataset: String,
    destination: String,
    withhold: bool,
) -> Reply<Exported> {
    deliver(workspace, live, move |store| {
        let destination = absolute(&destination, Error::DESTINATION)?;
        store.export_gedcom(&dataset, destination, withhold)
    })
    .await
}

/// The view chose the destination, so the reply does not repeat the path.
#[tauri::command]
pub async fn family_tree_backup(workspace: String, destination: String) -> Reply<()> {
    deliver(workspace, live, move |store| {
        store.backup(absolute(&destination, Error::DESTINATION)?)
    })
    .await
}

/// `null` when the tree is restored. A backup from another workspace restores nothing and answers
/// what to confirm. Send its fingerprint as `reviewed` after that.
#[tauri::command]
pub async fn family_tree_restore(
    workspace: String,
    source: String,
    reviewed: Option<String>,
) -> Reply<Option<Review>> {
    deliver(workspace, live, move |store| {
        let source = absolute(&source, super::snapshot::REJECTED)?;
        store.restore(source, reviewed.as_deref())
    })
    .await
}
