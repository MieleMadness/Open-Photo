//! Explicit fresh QA storage. This is not encryption or an access-control boundary.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static QA_PROFILE: OnceLock<Option<QaProfile>> = OnceLock::new();

struct QaProfile {
    root: PathBuf,
}

impl QaProfile {
    fn reserve(path: &Path) -> Result<Self, String> {
        if !path.is_absolute()
            || path
                .components()
                .any(|c| c == std::path::Component::ParentDir)
        {
            return Err("QA profile must be an absolute path without parent traversal".into());
        }
        let name = path
            .file_name()
            .ok_or("QA profile needs a new directory name")?;
        let parent = path.parent().ok_or("QA profile needs an existing parent")?;
        let parent =
            std::fs::canonicalize(parent).map_err(|e| format!("QA profile parent: {e}"))?;
        let root = parent.join(name);
        // Atomic reservation: never accept an existing directory, even if empty.
        // Failures leave only this new directory; no fallback to normal storage.
        std::fs::create_dir(&root).map_err(|e| format!("QA profile must be new: {e}"))?;
        let profile = Self { root };
        for child in ["data", "cache", "webview", "framework"] {
            std::fs::create_dir(profile.root.join(child)).map_err(|e| e.to_string())?;
        }
        std::fs::write(profile.root.join("QA-PROFILE.txt"),
            "Open Photo disposable QA profile. Not encrypted. New directory required on every launch.\n")
            .map_err(|e| e.to_string())?;
        Ok(profile)
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
}

pub(crate) fn configure(context: &mut tauri::Context<tauri::Wry>) -> Result<(), String> {
    let profile = std::env::var_os("OPENPHOTO_QA_PROFILE_DIRECTORY")
        .map(|path| {
            validate_webview_overrides(
                std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").as_deref(),
                std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").as_deref(),
            )?;
            QaProfile::reserve(Path::new(&path))
        })
        .transpose()?;
    if let Some(profile) = &profile {
        #[cfg(not(windows))]
        return Err("Isolated QA launch is currently supported only on Windows".into());
        #[cfg(windows)]
        {
            context.config_mut().app.app_directories_override = Some(
                tauri::utils::config::AppDirectoriesOverride::Root(profile.root.join("framework")),
            );
            for window in &mut context.config_mut().app.windows {
                // tauri-runtime 2.12.2's WindowConfig conversion omits data_directory.
                // Prevent automatic creation; use the explicit builder below instead.
                window.create = false;
            }
        }
    }
    QA_PROFILE
        .set(profile)
        .map_err(|_| "Profile already configured".to_string())
}

pub(crate) fn create_qa_windows(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(Some(profile)) = QA_PROFILE.get() {
        for window in &app.config().app.windows {
            tauri::WebviewWindowBuilder::from_config(app, window)?
                .data_directory(profile.root.join("webview"))
                .incognito(true)
                .build()?;
        }
    }
    Ok(())
}

fn validate_webview_overrides(
    folder: Option<&std::ffi::OsStr>,
    arguments: Option<&std::ffi::OsStr>,
) -> Result<(), String> {
    if folder.is_some()
        || arguments.is_some_and(|value| {
            value
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("user-data-dir")
        })
    {
        return Err("Remove WebView2 user-data overrides before isolated QA launch".into());
    }
    Ok(())
}

pub(crate) fn isolated() -> bool {
    QA_PROFILE.get().is_some_and(Option::is_some)
}

pub(crate) fn data_directory() -> Result<PathBuf, String> {
    if let Some(Some(profile)) = QA_PROFILE.get() {
        return Ok(profile.data());
    }
    dirs::data_local_dir()
        .map(|path| path.join("Open-Photo"))
        .ok_or_else(|| "Local application data folder unavailable".into())
}

pub(crate) fn cache_directory() -> Option<PathBuf> {
    if let Some(Some(profile)) = QA_PROFILE.get() {
        return Some(profile.cache());
    }
    dirs::cache_dir().map(|path| path.join("Open-Photo"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_profile_routes_stores_and_refuses_reuse_without_modification() {
        let root =
            std::env::temp_dir().join(format!("openphoto-profile-{}", crate::video_project::id()));
        let profile = QaProfile::reserve(&root).unwrap();
        assert_eq!(profile.data(), profile.root.join("data"));
        assert_eq!(profile.cache(), profile.root.join("cache"));
        for child in ["data", "cache", "webview"] {
            assert!(profile.root.join(child).is_dir());
        }
        let sentinel = profile.data().join("synthetic.txt");
        std::fs::write(&sentinel, b"unchanged").unwrap();
        assert!(QaProfile::reserve(&root).is_err());
        assert_eq!(std::fs::read(sentinel).unwrap(), b"unchanged");
        std::fs::remove_dir_all(profile.root).unwrap();
    }

    #[test]
    fn relative_empty_missing_parent_and_traversal_reject() {
        for path in [Path::new(""), Path::new("relative-profile")] {
            assert!(QaProfile::reserve(path).is_err());
        }
        let missing =
            std::env::temp_dir().join(format!("openphoto-missing-{}", crate::video_project::id()));
        assert!(QaProfile::reserve(&missing.join("child")).is_err());
        assert!(!missing.exists());
        assert!(QaProfile::reserve(&std::env::temp_dir().join("../qa-profile")).is_err());
    }

    #[test]
    fn inherited_webview_profile_overrides_reject_but_debug_port_is_allowed() {
        use std::ffi::OsStr;
        assert!(validate_webview_overrides(Some(OsStr::new("")), None).is_err());
        assert!(
            validate_webview_overrides(None, Some(OsStr::new("--USER-DATA-DIR=existing"))).is_err()
        );
        assert!(validate_webview_overrides(
            None,
            Some(OsStr::new("--remote-debugging-port=12345"))
        )
        .is_ok());
        assert!(validate_webview_overrides(None, None).is_ok());
    }
}
