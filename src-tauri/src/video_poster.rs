//! Bounded still previews for videos; video bytes never cross IPC.
use crate::{cache_disk, media_stream, video_engine, video_probe};
use base64::Engine;
use std::{
    ffi::{OsStr, OsString},
    fs,
    path::Path,
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};

pub struct PosterJobs {
    pub(crate) library: Arc<tokio::sync::Semaphore>,
    player: Arc<tokio::sync::Semaphore>,
}
impl Default for PosterJobs {
    fn default() -> Self {
        Self {
            library: Arc::new(tokio::sync::Semaphore::new(1)),
            player: Arc::new(tokio::sync::Semaphore::new(1)),
        }
    }
}
fn signature(source: &Path) -> Result<(u64, u128), String> {
    let m = fs::metadata(source).map_err(|e| e.to_string())?;
    Ok((
        m.len(),
        m.modified()
            .map_err(|e| e.to_string())?
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos(),
    ))
}
/// One full hash per request when we can exclude writes and replacement.
/// Never keep a file handle or an authorization in the disk cache.
struct FrameSource {
    source: crate::preview_source::PreviewSource,
    #[cfg(windows)]
    held: Option<fs::File>,
}

impl FrameSource {
    fn capture(path: &Path, expected: Option<&str>) -> Result<Self, String> {
        #[cfg(windows)]
        if let Ok(mut held) = media_stream::pin_read_only(path) {
            let version = crate::source_version::read_file_limited_cancellable(
                path,
                &mut held,
                u64::MAX,
                || Ok(()),
            )?;
            if expected.is_some_and(|value| value != version) {
                return Err("Source changed; Sync the library before previewing this file".into());
            }
            return Ok(Self {
                source: crate::preview_source::PreviewSource {
                    path: path.to_owned(),
                    version,
                },
                held: Some(held),
            });
        }
        Ok(Self {
            source: crate::preview_source::PreviewSource::capture(path, expected)?,
            #[cfg(windows)]
            held: None,
        })
    }

    fn verify(&self, before: (u64, u128)) -> Result<(), String> {
        if signature(&self.source.path)? != before {
            return Err("Video changed while its poster was generated".into());
        }
        #[cfg(windows)]
        if let Some(held) = &self.held {
            let path = &self.source.path;
            let current = fs::File::open(path).map_err(|e| e.to_string())?;
            if crate::recycle_source::same_open_file(held, &current) {
                return Ok(());
            }
        }
        self.source.verify()
    }
}

#[cfg(test)]
pub(crate) fn poster(
    engine: &Path,
    root: &str,
    path: &str,
    max_edge: u32,
) -> Result<String, String> {
    frame_at(engine, root, path, max_edge, None, None)
}

pub(crate) fn frame_at(
    engine: &Path,
    root: &str,
    path: &str,
    max_edge: u32,
    requested: Option<f64>,
    expected_source_version: Option<&str>,
) -> Result<String, String> {
    let source = media_stream::validated_video(root, path)?;
    let before = signature(&source)?;
    let identity = FrameSource::capture(&source, expected_source_version)?;
    let edge = max_edge.clamp(64, 640);
    if requested.is_some_and(|s| !s.is_finite() || s < 0.0 || s > 7200.0) {
        return Err("Invalid filmstrip timestamp".into());
    }
    let time_key = requested
        .map(|s| format!("{s:.3}"))
        .unwrap_or_else(|| "poster".into());
    let key = format!(
        "video-frame-v3:{}:{}:{}:{edge}:{time_key}",
        video_engine::VERSION,
        source.display(),
        identity.source.version
    );
    let (bytes, generated) = if let Some(bytes) = cache_disk::read(&key) {
        (bytes, false)
    } else {
        let info = video_probe::probe(engine, &source, || false)?;
        if info.hdr {
            return Err("HDR video posters require tested tone mapping".into());
        }
        if info.duration_seconds > 7200.0
            || u64::from(info.width) * u64::from(info.height) > 100_000_000
        {
            return Err("Video poster exceeds duration or frame-size limits".into());
        }
        let seconds = requested
            .unwrap_or((info.duration_seconds * 0.1).min(5.0))
            .min((info.duration_seconds - 0.001).max(0.0));
        let args: Vec<OsString> = [
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-threads",
            "2",
            "-filter_threads",
            "1",
            "-max_alloc",
            "268435456",
            "-protocol_whitelist",
            "file,pipe",
            "-format_whitelist",
            "mov,matroska,webm,avi",
            "-ss",
        ]
        .into_iter()
        .map(Into::into)
        .chain([
            format!("{seconds:.6}").into(),
            "-i".into(),
            source.clone().into(),
            "-map".into(),
            format!("0:{}", info.video_stream).into(),
            "-an".into(),
            "-sn".into(),
            "-dn".into(),
            "-frames:v".into(),
            "1".into(),
            "-vf".into(),
            format!("scale={edge}:{edge}:force_original_aspect_ratio=decrease:force_divisible_by=2:reset_sar=1").into(),
            "-pix_fmt".into(),
            "rgb24".into(),
            "-c:v".into(),
            "png".into(),
            "-threads:v".into(),
            "1".into(),
            "-f".into(),
            "image2pipe".into(),
            "pipe:1".into(),
        ])
        .collect();
        let borrowed: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
        let bytes = video_engine::run(
            &video_engine::tool(engine, "ffmpeg")?,
            &borrowed,
            Duration::from_secs(30),
        )?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.len() > 2 * 1024 * 1024 {
            return Err("Video poster did not produce a bounded PNG".into());
        }
        (bytes, true)
    };
    identity.verify(before)?;
    if generated {
        cache_disk::write(&key, &bytes);
    }
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}
#[tauri::command]
pub async fn video_poster(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, PosterJobs>,
    root: String,
    path: String,
    max_edge: u32,
    for_player: Option<bool>,
    expected_source_version: Option<String>,
) -> Result<String, String> {
    let engine = video_engine::directory(&app)?;
    // A large library's queued thumbnails must not delay the selected player's poster.
    let gate = if for_player.unwrap_or(false) {
        &jobs.player
    } else {
        &jobs.library
    };
    let permit = gate
        .clone()
        .acquire_owned()
        .await
        .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        frame_at(
            &engine,
            &root,
            &path,
            max_edge,
            None,
            expected_source_version.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Timeline-only frame lookup: path scoped, bounded, cached, and read-only.
#[tauri::command]
pub async fn video_timeline_frame(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, PosterJobs>,
    root: String,
    path: String,
    seconds: f64,
) -> Result<String, String> {
    if !seconds.is_finite() || !(0.0..=7200.0).contains(&seconds) {
        return Err("Invalid filmstrip timestamp".into());
    }
    let engine = video_engine::directory(&app)?;
    let permit = jobs
        .library
        .clone()
        .acquire_owned()
        .await
        .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        frame_at(&engine, &root, &path, 160, Some(seconds), None)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn pinned_video_rejects_stale_versions_and_releases_writers() {
        let path = std::env::temp_dir().join(format!("poster-{}.mp4", crate::video_project::id()));
        fs::write(&path, b"generated first").unwrap();
        let before = signature(&path).unwrap();
        let identity = FrameSource::capture(&path, None).unwrap();
        assert!(identity.held.is_some());
        assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
        identity.verify(before).unwrap();
        assert!(identity.verify((before.0 + 1, before.1)).is_err());
        let version = identity.source.version.clone();
        drop(identity);
        let mut writer = fs::OpenOptions::new().write(true).open(&path).unwrap();
        let fallback = FrameSource::capture(&path, Some(&version)).unwrap();
        assert!(fallback.held.is_none());
        let time = writer.metadata().unwrap().modified().unwrap();
        std::io::Write::write_all(&mut writer, b"generated other").unwrap();
        writer.set_modified(time).unwrap();
        drop(writer);
        assert!(fallback.verify(before).is_err());
        assert!(FrameSource::capture(&path, Some(&version)).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "requires the generated probe.mp4 in OPENPHOTO_TEST_VIDEO_DIR"]
    fn cached_poster_profile() {
        let input = std::path::PathBuf::from(std::env::var_os("OPENPHOTO_TEST_VIDEO_DIR").unwrap())
            .join("probe.mp4");
        let dir =
            std::env::temp_dir().join(format!("cached-poster-{}", crate::video_project::id()));
        fs::create_dir(&dir).unwrap();
        let _cache = cache_disk::test_directory(dir.join("previews"));
        let file = dir.join("copy.mp4");
        fs::copy(input, &file).unwrap();
        let root = dir.to_str().unwrap();
        let path = file.to_str().unwrap();
        let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/video-engine");
        let version = crate::source_version::read(&file).unwrap();
        let expected = frame_at(&engine, root, path, 320, None, Some(&version)).unwrap();
        // Without an engine a cache miss must fail. Request write sharing only
        // on this disposable copy to exercise the fallback with identical data.
        for pinned in [false, true, true, false] {
            let writer = (!pinned).then(|| fs::OpenOptions::new().write(true).open(&file).unwrap());
            let started = std::time::Instant::now();
            let result = frame_at(
                &dir.join("no-engine"),
                root,
                path,
                320,
                None,
                Some(&version),
            )
            .unwrap();
            assert_eq!(expected, result);
            println!("pinned={pinned} elapsed={:?}", started.elapsed());
            drop(writer);
        }
        assert_eq!(version, crate::source_version::read(&file).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }
}
