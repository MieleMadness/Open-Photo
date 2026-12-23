//! Authorize individual validated videos for Tauri's range-aware asset protocol.
use tauri::Manager;

/// Pin a validated original only for the duration of one verification.
/// A writer or incompatible filesystem leaves the caller on its full recheck path.
#[cfg(windows)]
pub(crate) fn pin_read_only(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
}

#[tauri::command]
pub async fn video_source(
    app: tauri::AppHandle,
    root: String,
    path: String,
) -> Result<String, String> {
    // Filesystem checks may block on a large or remote collection.
    let path = tauri::async_runtime::spawn_blocking(move || validated_video(&root, &path))
        .await
        .map_err(|error| error.to_string())??;
    app.asset_protocol_scope()
        .allow_file(&path)
        .map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

pub(crate) fn validated_video(root: &str, path: &str) -> Result<std::path::PathBuf, String> {
    let path = crate::safe_media_path(root, path)?;
    if !matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "mov" | "mp4" | "m4v" | "avi" | "mkv" | "webm"
    ) {
        return Err("Select a video for playback".into());
    }
    Ok(path)
}
