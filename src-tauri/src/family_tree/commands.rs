//! Window commands for the genealogy store. They are not registered in `lib.rs`.
//!
//! The view names the workspace it is showing. Every reply, including a failure,
//! repeats that ID so the view can drop one that arrives after a switch.
use super::{
    error::{Code, Error},
    store::{default_root, Delivery, Store},
};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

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

/// The view chose the destination, so the reply does not repeat the path.
#[tauri::command]
pub async fn family_tree_backup(workspace: String, destination: String) -> Reply<()> {
    deliver(workspace, live, move |store| {
        store.backup(absolute(&destination, Error::DESTINATION)?)
    })
    .await
}

#[tauri::command]
pub async fn family_tree_restore(workspace: String, source: String) -> Reply<()> {
    deliver(workspace, live, move |store| {
        store.restore(absolute(&source, super::snapshot::REJECTED)?)
    })
    .await
}
