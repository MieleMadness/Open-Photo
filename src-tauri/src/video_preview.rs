//! Session-owned playback derivatives. Originals are never opened for writing.
use crate::{
    video_engine,
    video_probe::{self, VideoInfo},
};
use base64::Engine;
use serde::Serialize;
use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::Manager;

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
const MAX_PROXY_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Serialize)]
pub struct FilmFrame {
    pub seconds: f64,
    pub image: String,
}
#[derive(Clone, Serialize)]
pub struct PreviewAssets {
    pub source: String,
    pub proxy: bool,
    pub info: VideoInfo,
    pub filmstrip: Vec<FilmFrame>,
    pub warnings: Vec<String>,
    #[serde(skip)]
    pub(crate) transition: Option<crate::video_workspace::transitions::RenderBinding>,
    #[cfg(windows)]
    #[serde(skip)]
    pub(crate) source_ownership: Option<Arc<crate::crossfade_windows_guard::PinnedMedia>>,
}
#[derive(Clone, Serialize)]
pub struct PreviewStatus {
    state: &'static str,
    result: Option<PreviewAssets>,
    error: Option<String>,
}
struct Job {
    disposal_work: crate::render_work::Work,
    id: String,
    cancel: AtomicBool,
    status: Mutex<PreviewStatus>,
    directory: Mutex<Option<PathBuf>>,
}
impl Job {
    fn dispose_directory(&mut self, remove: impl FnOnce(PathBuf)) {
        if let Ok(directory) = self.directory.get_mut() {
            if let Some(directory) = directory.take() {
                // Cache disposal may occur long after the worker exits (for example,
                // when a retained status request releases the final job reference).
                let Ok(_work) = self.disposal_work.begin() else {
                    return;
                };
                remove(directory);
            }
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.dispose_directory(|directory| {
            let _ = fs::remove_dir_all(directory);
        });
    }
}
pub struct PreviewJobs {
    pub(crate) render_work: crate::render_work::Work,
    current: Mutex<Option<Arc<Job>>>,
    gate: Arc<tokio::sync::Semaphore>,
}
impl Default for PreviewJobs {
    fn default() -> Self {
        Self {
            render_work: crate::render_work::Work::default(),
            current: Mutex::new(None),
            gate: Arc::new(tokio::sync::Semaphore::new(1)),
        }
    }
}
impl PreviewJobs {
    pub(crate) fn processing_gate(&self) -> Arc<tokio::sync::Semaphore> {
        self.gate.clone()
    }
    fn replace(&self, job: Arc<Job>) -> Result<(), String> {
        if let Some(previous) = self.current.lock().map_err(|e| e.to_string())?.replace(job) {
            previous.cancel.store(true, Ordering::SeqCst);
        }
        Ok(())
    }
    fn cancel(&self, id: &str) -> Result<(), String> {
        let mut current = self.current.lock().map_err(|e| e.to_string())?;
        if current.as_ref().is_some_and(|job| job.id == id) {
            if let Some(job) = current.take() {
                job.cancel.store(true, Ordering::SeqCst);
            }
        }
        Ok(())
    }
}
impl Drop for PreviewJobs {
    fn drop(&mut self) {
        if let Ok(Some(job)) = self.current.get_mut() {
            job.cancel.store(true, Ordering::SeqCst);
        }
    }
}
fn cancelled(job: &Job) -> bool {
    job.cancel.load(Ordering::SeqCst)
}
fn new_id() -> String {
    format!(
        "preview-{:x}-{:x}-{:x}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    )
}
const ABANDONED_AFTER: Duration = Duration::from_secs(86400);

fn digits(value: &str, count: usize) -> bool {
    value.len() == count && value.bytes().all(|b| b.is_ascii_digit())
}
/// `new_id` and `video_project::id` share a process, time and sequence layout.
fn generated_id(value: &str) -> Option<u32> {
    let parts: Vec<_> = value.split('-').collect();
    if parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty() || !part.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
    {
        return None;
    }
    u32::from_str_radix(parts[0], 16).ok()
}
fn generated_preview_file(name: &str) -> bool {
    matches!(
        name,
        "preview.mp4" | "edited-preview.mp4" | "sequence-preview.mp4"
    ) || name
        .strip_prefix("frame-")
        .and_then(|rest| rest.strip_suffix(".jpg"))
        .is_some_and(|index| digits(index, 1))
}
// Names written by video_sequence_render and sequence_crossfade_render.
fn generated_part_file(name: &str) -> bool {
    let numbered = |prefix: &str, suffix: &str| {
        name.strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
    };
    name == "sequence.ffconcat"
        || numbered("photo-", ".png").is_some_and(|index| digits(index, 4))
        || ["clip-", "body-", "blend-", "incoming-", "outgoing-"]
            .iter()
            .any(|prefix| numbered(prefix, ".mkv").is_some_and(|index| digits(index, 4)))
        || ["title-", "body-title-", "blend-title-"]
            .iter()
            .any(|prefix| {
                numbered(prefix, ".txt")
                    .and_then(|index| index.split_once('-'))
                    .is_some_and(|(clip, title)| digits(clip, 4) && digits(title, 3))
            })
}
/// List a folder's files only when every entry is an ordinary generated file.
/// `parts` collects the one permitted level of generated render subfolders.
fn generated_files(
    directory: &Path,
    expected: fn(&str) -> bool,
    mut parts: Option<&mut Vec<PathBuf>>,
) -> Option<Vec<PathBuf>> {
    let mut files = vec![];
    for entry in fs::read_dir(directory).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name();
        let name = name.to_str()?;
        let kind = entry.file_type().ok()?;
        if kind.is_file() && expected(name) {
            files.push(entry.path());
        } else if kind.is_dir()
            && name
                .strip_prefix(".openphoto-parts-")
                .and_then(generated_id)
                .is_some()
        {
            parts.as_mut()?.push(entry.path());
        } else {
            return None;
        }
    }
    Some(files)
}
/// Inspect everything first: a folder with unknown content is left untouched.
/// Directories are removed only when empty, so later additions also survive.
fn remove_generated_preview(directory: &Path) -> Option<()> {
    let mut parts = vec![];
    let mut files = generated_files(directory, generated_preview_file, Some(&mut parts))?;
    for part in &parts {
        files.extend(generated_files(part, generated_part_file, None)?);
    }
    for file in files {
        fs::remove_file(file).ok()?;
    }
    for part in parts {
        fs::remove_dir(part).ok()?;
    }
    fs::remove_dir(directory).ok()
}
/// Uncertain answers count as running. A reused process ID only delays removal.
#[cfg(windows)]
pub(crate) fn process_running(pid: u32) -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0},
        System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
    };
    // SAFETY: no pointers are passed; a returned handle is owned here and closed once.
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if process.is_null() {
            return GetLastError() != ERROR_INVALID_PARAMETER;
        }
        let ended = WaitForSingleObject(process, 0) == WAIT_OBJECT_0;
        CloseHandle(process);
        !ended
    }
}
// Development platforms without a process filesystem keep the age rule alone.
#[cfg(not(windows))]
pub(crate) fn process_running(pid: u32) -> bool {
    Path::new("/proc").join(pid.to_string()).exists()
}
// Remove only our old derivative folders. Recent folders may belong to another app instance.
fn prune_abandoned(root: &Path) {
    prune_older_than(root, ABANDONED_AFTER);
}
fn prune_older_than(root: &Path, minimum_age: Duration) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|name| name.strip_prefix("preview-"))
            .and_then(generated_id)
        else {
            continue;
        };
        if entry
            .file_type()
            .is_ok_and(|t| t.is_dir() && !t.is_symlink())
            && entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok())
                .is_some_and(|age| age > minimum_age)
            && !process_running(pid)
        {
            let _ = remove_generated_preview(&entry.path());
        }
    }
}
fn call(
    engine: &Path,
    args: Vec<OsString>,
    timeout: Duration,
    cancel: impl Fn() -> bool,
) -> Result<(), String> {
    let borrowed: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
    video_engine::run_until(
        &video_engine::tool(engine, "ffmpeg")?,
        &borrowed,
        timeout,
        cancel,
    )
    .map(|_| ())
}
fn input_args(source: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "-nostdin",
        "-v",
        "error",
        "-n",
        "-max_alloc",
        "268435456",
        "-threads",
        "2",
        "-filter_threads",
        "1",
        "-protocol_whitelist",
        "file,pipe",
        "-format_whitelist",
        "mov,matroska,webm,avi",
    ]
    .into_iter()
    .map(Into::into)
    .collect();
    args.push("-i".into());
    args.push(source.into());
    args
}
fn signature(path: &Path) -> Result<(u64, SystemTime), String> {
    let m = fs::metadata(path).map_err(|e| e.to_string())?;
    Ok((m.len(), m.modified().map_err(|e| e.to_string())?))
}

// Leave 20% for mux overhead and encoder rate variation. This is a target,
// not the size guard. Keep both the FFmpeg cap and final file validation.
fn proxy_profile(seconds: f64, audio: bool) -> (u32, u32, u32) {
    let total_kbps = (MAX_PROXY_BYTES as f64 * 8.0 * 0.8 / seconds / 1000.) as u32;
    let video_kbps = total_kbps
        .saturating_sub(if audio { 128 } else { 0 })
        .clamp(320, 2000);
    let (width, height) = match video_kbps {
        0..=499 => (512, 288),
        500..=749 => (640, 360),
        750..=1199 => (768, 432),
        _ => (960, 540),
    };
    (width, height, video_kbps)
}

pub(crate) fn build_assets(
    engine: &Path,
    source: &Path,
    directory: &Path,
    proxy: bool,
    filmstrip_requested: bool,
    cancel: impl Fn() -> bool,
) -> Result<PreviewAssets, String> {
    let before = signature(source)?;
    let info = video_probe::probe(engine, source, &cancel)?;
    if info.hdr {
        return Err("HDR compatible previews and filmstrips require tested tone mapping. Use original playback or the Windows player for this clip.".into());
    }
    if info.duration_seconds > 7200.0
        || u64::from(info.width) * u64::from(info.height) > 100_000_000
    {
        return Err(
            "Preview generation supports videos up to two hours and 100 megapixels per frame."
                .into(),
        );
    }
    let destination = directory.join("preview.mp4");
    let mut warnings = vec![];
    if proxy {
        let mut args = input_args(source);
        // Preserve relative stream offsets and presentation timing, including VFR.
        args.splice(
            0..0,
            [OsString::from("-copyts"), OsString::from("-start_at_zero")],
        );
        args.extend(["-map".into(), format!("0:{}", info.video_stream).into()]);
        if let Some(audio) = info.audio.first() {
            args.extend(["-map".into(), format!("0:{}", audio.stream).into()]);
        }
        let (width, height, rate) = proxy_profile(info.duration_seconds, !info.audio.is_empty());
        let scale=format!("scale=w='min({width},iw*sar)':h='min({height},ih)':force_original_aspect_ratio=decrease:force_divisible_by=2:reset_sar=1");
        let bitrate = format!("{rate}k");
        let max_bytes = MAX_PROXY_BYTES.to_string();
        if rate < 2000 {
            warnings.push(
                "Preview quality is reduced for this long video. Export quality is unchanged."
                    .into(),
            );
        }
        args.extend(
            [
                "-vf",
                &scale,
                "-fps_mode",
                "vfr",
                "-enc_time_base:v",
                info.time_base.as_deref().unwrap_or("1/1000000"),
                "-c:v",
                "libopenh264",
                "-force_key_frames:v",
                video_engine::H264_KEYFRAME_EXPRESSION,
                "-b:v",
                &bitrate,
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-b:a",
                "128k",
                "-ac",
                "2",
                "-map_metadata",
                "-1",
                "-movflags",
                "+faststart",
                "-movie_timescale",
                "90000",
                "-fs",
                &max_bytes,
            ]
            .into_iter()
            .map(Into::into),
        );
        args.push(destination.clone().into());
        call(engine, args, Duration::from_secs(1800), &cancel)?;
        let output = video_probe::probe(engine, &destination, &cancel)?;
        if (output.duration_seconds - info.duration_seconds).abs() > 0.15
            || output.rotation_degrees.abs() > 0.01
            || output.width > width
            || output.height > height
            || fs::metadata(&destination).map_err(|e| e.to_string())?.len() >= MAX_PROXY_BYTES
        {
            return Err("Compatible preview failed timing, orientation, or size validation. Try original playback.".into());
        }
        if info.audio.len() > 1 {
            warnings.push(
                "Compatible preview plays the first audio track only; the original is unchanged."
                    .into(),
            );
        }
    }
    let playback = if proxy { &destination } else { source };
    let mut filmstrip = vec![];
    // Small, bounded JPEGs cross IPC; video bytes always use streaming.
    let samples = if filmstrip_requested { 6 } else { 0 };
    for index in 0..samples {
        if cancel() {
            return Err("Video preview cancelled".into());
        }
        let seconds = info.duration_seconds * (index as f64 + 0.5) / 6.0;
        let frame = directory.join(format!("frame-{index}.jpg"));
        let mut args = input_args(playback);
        let input_position = args.iter().position(|arg| arg == "-i").unwrap();
        args.splice(
            input_position..input_position,
            ["-ss".into(), format!("{seconds:.6}").into()],
        );
        args.extend([
            "-map".into(),
            if proxy {
                "0:v:0".into()
            } else {
                format!("0:{}", info.video_stream).into()
            },
        ]);
        args.extend(
            [
                "-an",
                "-frames:v",
                "1",
                "-vf",
                "scale=160:90:force_original_aspect_ratio=decrease:reset_sar=1",
                "-q:v",
                "5",
                "-update",
                "1",
            ]
            .into_iter()
            .map(Into::into),
        );
        args.push(frame.clone().into());
        if let Err(error) = call(engine, args, Duration::from_secs(20), &cancel) {
            if cancel() {
                return Err(error);
            }
            warnings.push(
                "Some filmstrip frames could not be generated. Playback remains available.".into(),
            );
            break;
        }
        if !fs::metadata(&frame).is_ok_and(|m| m.len() <= 64 * 1024) {
            warnings.push("A filmstrip frame was unavailable or exceeded its size limit. Playback remains available.".into());
            break;
        }
        let bytes = fs::read(&frame).map_err(|e| e.to_string())?;
        filmstrip.push(FilmFrame {
            seconds,
            image: format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            ),
        });
    }
    if before != signature(source)? {
        return Err(
            "The source changed while creating the preview. Reopen it and try again.".into(),
        );
    }
    if cancel() {
        return Err("Video preview cancelled".into());
    }
    Ok(PreviewAssets {
        transition: None,
        #[cfg(windows)]
        source_ownership: None,
        source: playback.to_string_lossy().into_owned(),
        proxy,
        info,
        filmstrip,
        warnings,
    })
}

#[tauri::command]
pub fn start_video_preview(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, PreviewJobs>,
    root: String,
    path: String,
    proxy: bool,
    filmstrip: Option<bool>,
) -> Result<String, String> {
    let _admission = jobs.render_work.begin()?;
    let source = crate::media_stream::validated_video(&root, &path)?;
    start_job(app, jobs, source, proxy, filmstrip.unwrap_or(true), None)
}

#[tauri::command]
pub fn start_video_project_preview(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, PreviewJobs>,
    root: String,
    project: crate::video_project::Project,
) -> Result<String, String> {
    let _admission = jobs.render_work.begin()?;
    crate::video_project::validate(&project)?;
    start_job(
        app,
        jobs,
        PathBuf::new(),
        true,
        false,
        Some(ProjectPreview::Single(root, Box::new(project))),
    )
}

pub(crate) fn start_transition_preview(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, PreviewJobs>,
    request: crate::video_workspace::transitions::TransitionRenderRequest,
) -> Result<String, String> {
    let _admission = jobs.render_work.begin()?;
    request.validate()?;
    start_job(
        app,
        jobs,
        PathBuf::new(),
        true,
        false,
        Some(ProjectPreview::Transition(request)),
    )
}
enum ProjectPreview {
    Single(String, Box<crate::video_project::Project>),
    Sequence(Box<crate::video_sequence_render::Snapshot>),
    Transition(crate::video_workspace::transitions::TransitionRenderRequest),
}
pub(crate) fn start_sequence_preview(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, PreviewJobs>,
    snapshot: crate::video_sequence_render::Snapshot,
) -> Result<String, String> {
    let _admission = jobs.render_work.begin()?;
    snapshot.validate()?;
    start_job(
        app,
        jobs,
        PathBuf::new(),
        true,
        false,
        Some(ProjectPreview::Sequence(Box::new(snapshot))),
    )
}
fn start_job(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, PreviewJobs>,
    source: PathBuf,
    proxy: bool,
    filmstrip: bool,
    project: Option<ProjectPreview>,
) -> Result<String, String> {
    let work = jobs.render_work.begin()?;
    let engine = video_engine::directory(&app)?;
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("video-preview-v1");
    let job = Arc::new(Job {
        disposal_work: jobs.render_work.clone(),
        id: new_id(),
        cancel: AtomicBool::new(false),
        status: Mutex::new(PreviewStatus {
            state: "queued",
            result: None,
            error: None,
        }),
        directory: Mutex::new(None),
    });
    let id = job.id.clone();
    jobs.replace(job.clone())?;
    let gate = jobs.gate.clone();
    tauri::async_runtime::spawn(async move {
        let permit = gate.acquire_owned().await;
        let Ok(permit) = permit else {
            return;
        };
        if cancelled(&job) {
            return;
        }
        let _ = tauri::async_runtime::spawn_blocking(move || {
            // Tuple fields drop in order, including on panic: job cleanup precedes idle.
            let owned = (job, work);
            let job = owned.0.clone();
            let _permit = permit;
            let _media = crate::ai_work_gate::media_priority();
            let result = (|| {
                fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
                prune_abandoned(&cache);
                let directory = cache.join(&job.id);
                fs::create_dir(&directory).map_err(|e| e.to_string())?;
                *job.directory.lock().map_err(|e| e.to_string())? = Some(directory.clone());
                job.status.lock().map_err(|e| e.to_string())?.state = "running";
                let result = match project {
                    Some(ProjectPreview::Single(root, project)) => {
                        crate::video_edit_preview::build(
                            &engine,
                            &root,
                            &project,
                            &directory,
                            || cancelled(&job),
                        )?
                    }
                    Some(ProjectPreview::Sequence(snapshot)) => {
                        crate::video_sequence_render::build_preview(
                            &engine,
                            &snapshot,
                            &directory,
                            || cancelled(&job),
                        )?
                    }
                    Some(ProjectPreview::Transition(request)) => {
                        let snapshot =
                            crate::video_workspace::transitions::snapshot_request(request, || {
                                cancelled(&job)
                            })?;
                        crate::video_sequence_render::build_preview(
                            &engine,
                            &snapshot,
                            &directory,
                            || cancelled(&job),
                        )?
                    }
                    None => build_assets(&engine, &source, &directory, proxy, filmstrip, || {
                        cancelled(&job)
                    })?,
                };
                if cancelled(&job) {
                    return Err("Video preview cancelled".into());
                }
                app.asset_protocol_scope()
                    .allow_file(&result.source)
                    .map_err(|e| e.to_string())?;
                Ok(result)
            })();
            if let Ok(mut status) = job.status.lock() {
                *status = match result {
                    Ok(result) => PreviewStatus {
                        state: "complete",
                        result: Some(result),
                        error: None,
                    },
                    Err(error) => PreviewStatus {
                        state: "failed",
                        result: None,
                        error: Some(error),
                    },
                };
            };
        })
        .await;
    });
    Ok(id)
}
#[tauri::command]
pub async fn video_preview_status(
    jobs: tauri::State<'_, PreviewJobs>,
    id: String,
) -> Result<PreviewStatus, String> {
    let job = jobs
        .current
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .filter(|job| job.id == id)
        .cloned()
        .ok_or("Video preview no longer active")?;
    let result = job.status.lock().map_err(|e| e.to_string())?.clone();
    if let Some(binding) = result.result.as_ref().and_then(|r| r.transition.clone()) {
        #[cfg(windows)]
        if result
            .result
            .as_ref()
            .and_then(|r| r.source_ownership.as_ref())
            .is_none_or(|pins| pins.count() == 0)
        {
            jobs.cancel(&id)?;
            return Err("Transition preview lost its source ownership".into());
        }
        let current = tauri::async_runtime::spawn_blocking(move || binding.current())
            .await
            .map_err(|e| e.to_string())?;
        if !matches!(current, Ok(true)) {
            jobs.cancel(&id)?;
            return Err(current.err().unwrap_or_else(|| {
                "Workspace or transitions changed; rebuild the preview".into()
            }));
        }
    }
    Ok(result)
}
#[tauri::command]
pub fn cancel_video_preview(jobs: tauri::State<'_, PreviewJobs>, id: String) -> Result<(), String> {
    jobs.cancel(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_target_scales_with_duration_and_reserves_room_for_audio() {
        assert_eq!(proxy_profile(600., true), (960, 540, 2000));
        assert!(proxy_profile(3600., false).2 > proxy_profile(3600., true).2);
        for seconds in [1800, 2700, 3600, 5400, 7200] {
            for audio in [true, false] {
                let (w, h, rate) = proxy_profile(seconds as f64, audio);
                let total = rate + if audio { 128 } else { 0 };
                assert!(u64::from(total) * 125 * seconds <= MAX_PROXY_BYTES * 8 / 10);
                assert_eq!(w * 9, h * 16);
            }
        }
    }

    // Process IDs are far below this value, so no running owner can be found.
    const ENDED_OWNER: &str = "fffffffc";
    #[test]
    fn abandoned_pruning_removes_generated_folders_and_keeps_unknown_content() {
        let f = DisposalFixture::new();
        let cache = f.root.join("video-preview-v1");
        let folder = |name: String, files: &[&str]| {
            let path = cache.join(name);
            fs::create_dir_all(&path).unwrap();
            for file in files {
                fs::write(path.join(file), b"x").unwrap();
            }
            path
        };
        let complete = folder(
            format!("preview-{ENDED_OWNER}-1-0"),
            &["preview.mp4", "frame-0.jpg", "frame-5.jpg"],
        );
        let sequence = folder(
            format!("preview-{ENDED_OWNER}-1-1"),
            &["sequence-preview.mp4"],
        );
        let parts = sequence.join(format!(".openphoto-parts-{ENDED_OWNER}-1-0"));
        fs::create_dir(&parts).unwrap();
        for file in [
            "clip-0000.mkv",
            "photo-0001.png",
            "title-0000-001.txt",
            "blend-title-0001-000.txt",
            "sequence.ffconcat",
        ] {
            fs::write(parts.join(file), b"x").unwrap();
        }
        let empty = folder(format!("preview-{ENDED_OWNER}-1-2"), &[]);
        let unknown = folder(
            format!("preview-{ENDED_OWNER}-1-3"),
            &["preview.mp4", "holiday.mp4"],
        );
        let nested = folder(format!("preview-{ENDED_OWNER}-1-4"), &["preview.mp4"]);
        let nested_parts = nested.join(format!(".openphoto-parts-{ENDED_OWNER}-1-0"));
        fs::create_dir(&nested_parts).unwrap();
        fs::write(nested_parts.join("notes.txt"), b"mine").unwrap();
        let running = folder(
            format!("preview-{:x}-1-5", std::process::id()),
            &["preview.mp4"],
        );
        let other = folder("preview-abc".into(), &["preview.mp4"]);

        // The ordinary age limit keeps every recent folder.
        prune_abandoned(&cache);
        assert!([&complete, &sequence, &empty].iter().all(|p| p.is_dir()));

        std::thread::sleep(Duration::from_millis(50));
        prune_older_than(&cache, Duration::ZERO);
        assert!([&complete, &sequence, &empty].iter().all(|p| !p.exists()));
        assert_eq!(fs::read(unknown.join("holiday.mp4")).unwrap(), b"x");
        assert!(unknown.join("preview.mp4").is_file());
        assert_eq!(fs::read(nested_parts.join("notes.txt")).unwrap(), b"mine");
        assert!(nested.join("preview.mp4").is_file());
        assert!(running.join("preview.mp4").is_file());
        assert!(other.join("preview.mp4").is_file());
        f.assert_originals();
    }
    #[test]
    fn generated_preview_names_are_exact() {
        assert!(generated_id(&new_id()["preview-".len()..]).is_some());
        assert!(generated_id(&crate::video_project::id()).is_some());
        for id in ["", "1-2", "1-2-3-4", "1--3", "G-1-2", "1ffffffff-1-2"] {
            assert!(generated_id(id).is_none());
        }
        for name in ["frame-.jpg", "frame-10.jpg", "Preview.mp4", "clip-0000.mkv"] {
            assert!(!generated_preview_file(name));
        }
        for name in [
            "clip-1.mkv",
            "title-0000.txt",
            "photo-0000.jpg",
            "notes.txt",
        ] {
            assert!(!generated_part_file(name));
        }
        for name in ["incoming-0001.mkv", "body-title-0002-019.txt"] {
            assert!(generated_part_file(name));
        }
    }

    fn job(work: &crate::render_work::Work) -> Arc<Job> {
        Arc::new(Job {
            disposal_work: work.clone(),
            id: new_id(),
            cancel: AtomicBool::new(false),
            status: Mutex::new(PreviewStatus {
                state: "queued",
                result: None,
                error: None,
            }),
            directory: Mutex::new(None),
        })
    }
    #[test]
    fn obsolete_cancel_does_not_stop_the_new_job_and_cleanup_waits_for_worker() {
        let jobs = PreviewJobs::default();
        let old = job(&jobs.render_work);
        let new = job(&jobs.render_work);
        let root = std::env::temp_dir().join(new_id());
        fs::create_dir(&root).unwrap();
        let owned = root.join("owned");
        fs::create_dir(&owned).unwrap();
        fs::write(owned.join("partial.mp4"), b"partial").unwrap();
        let unrelated = root.join("original.mp4");
        fs::write(&unrelated, b"original").unwrap();
        *old.directory.lock().unwrap() = Some(owned.clone());
        jobs.replace(old.clone()).unwrap();
        jobs.replace(new.clone()).unwrap();
        assert!(cancelled(&old));
        assert!(owned.exists());
        jobs.cancel(&old.id).unwrap();
        assert!(!cancelled(&new));
        drop(old);
        assert!(!owned.exists());
        assert_eq!(fs::read(&unrelated).unwrap(), b"original");
        jobs.cancel(&new.id).unwrap();
        assert!(cancelled(&new));
        fs::remove_dir_all(root).unwrap();
    }
    struct DisposalFixture {
        root: PathBuf,
        owned: PathBuf,
    }
    impl DisposalFixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("openphoto-disposal-{}", new_id()));
            let owned = root.join("owned");
            fs::create_dir_all(&owned).unwrap();
            fs::write(owned.join("preview.mp4"), b"generated fixture").unwrap();
            fs::write(root.join("original.mp4"), b"original fixture").unwrap();
            fs::write(root.join("original.xmp"), b"xmp fixture").unwrap();
            Self { root, owned }
        }
        fn assert_originals(&self) {
            assert_eq!(
                fs::read(self.root.join("original.mp4")).unwrap(),
                b"original fixture"
            );
            assert_eq!(
                fs::read(self.root.join("original.xmp")).unwrap(),
                b"xmp fixture"
            );
        }
    }
    impl Drop for DisposalFixture {
        fn drop(&mut self) {
            assert_eq!(self.root.parent(), Some(std::env::temp_dir().as_path()));
            assert!(self
                .root
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("openphoto-disposal-"));
            let _ = fs::remove_dir_all(&self.root);
        }
    }
    #[test]
    fn retained_status_reference_observes_disposal_after_registry_cancellation() {
        let f = DisposalFixture::new();
        let jobs = PreviewJobs::default();
        let completed = job(&jobs.render_work);
        *completed.directory.lock().unwrap() = Some(f.owned.clone());
        jobs.replace(completed.clone()).unwrap();
        let status = completed.clone();
        let stamp = jobs.render_work.idle_stamp().unwrap();
        jobs.cancel(&completed.id).unwrap();
        drop(completed);
        jobs.render_work.recheck(stamp).unwrap();
        assert!(f.owned.exists());
        drop(status);
        assert!(!f.owned.exists());
        assert!(jobs.render_work.recheck(stamp).is_err());
        f.assert_originals();
    }
    #[test]
    fn replacement_disposal_does_not_end_an_independent_running_worker() {
        let f = DisposalFixture::new();
        let jobs = PreviewJobs::default();
        let completed = job(&jobs.render_work);
        *completed.directory.lock().unwrap() = Some(f.owned.clone());
        jobs.replace(completed).unwrap();
        let worker = jobs.render_work.begin().unwrap();
        jobs.replace(job(&jobs.render_work)).unwrap();
        assert!(!f.owned.exists());
        assert!(jobs.render_work.idle_stamp().is_err());
        drop(worker);
        assert!(jobs.render_work.idle_stamp().is_ok());
        f.assert_originals();
    }
    #[test]
    fn disposal_remains_pending_during_the_removal_callback() {
        let f = DisposalFixture::new();
        let work = crate::render_work::Work::default();
        let mut completed = Arc::try_unwrap(job(&work)).ok().unwrap();
        *completed.directory.get_mut().unwrap() = Some(f.owned.clone());
        let stamp = work.idle_stamp().unwrap();
        completed.dispose_directory(|path| {
            assert_eq!(path, f.owned);
            assert!(work.idle_stamp().is_err());
            fs::remove_dir_all(path).unwrap();
            assert!(work.idle_stamp().is_err());
        });
        assert!(work.idle_stamp().is_ok());
        assert!(work.recheck(stamp).is_err());
        f.assert_originals();
    }
    #[test]
    fn no_directory_does_not_start_disposal_work_or_call_removal() {
        let work = crate::render_work::Work::default();
        let stamp = work.idle_stamp().unwrap();
        let mut completed = Arc::try_unwrap(job(&work)).ok().unwrap();
        completed.dispose_directory(|_| panic!("no directory"));
        drop(completed);
        work.recheck(stamp).unwrap();
    }
    #[test]
    fn unavailable_accounting_preserves_the_directory_without_attempting_removal() {
        let f = DisposalFixture::new();
        let work = crate::render_work::Work::unavailable_fixture();
        let mut completed = Arc::try_unwrap(job(&work)).ok().unwrap();
        *completed.directory.get_mut().unwrap() = Some(f.owned.clone());
        completed.dispose_directory(|_| panic!("unobserved removal"));
        drop(completed);
        assert!(f.owned.exists());
        assert!(work.idle_stamp().is_err());
        f.assert_originals();
    }
    #[test]
    fn failed_removal_is_observed_without_claiming_the_cache_was_removed() {
        let f = DisposalFixture::new();
        let work = crate::render_work::Work::default();
        let mut completed = Arc::try_unwrap(job(&work)).ok().unwrap();
        *completed.directory.get_mut().unwrap() = Some(f.owned.clone());
        let stamp = work.idle_stamp().unwrap();
        completed.dispose_directory(|_| {
            assert!(work.idle_stamp().is_err());
        });
        assert!(f.owned.exists());
        assert!(work.idle_stamp().is_ok());
        assert!(work.recheck(stamp).is_err());
        f.assert_originals();
    }
    #[test]
    fn unwinding_removal_releases_observation_without_repeating_the_attempt() {
        let f = DisposalFixture::new();
        let work = crate::render_work::Work::default();
        let mut completed = Arc::try_unwrap(job(&work)).ok().unwrap();
        *completed.directory.get_mut().unwrap() = Some(f.owned.clone());
        let stamp = work.idle_stamp().unwrap();
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || completed.dispose_directory(|_| panic!("fixture"))
        ))
        .is_err());
        assert!(work.idle_stamp().is_ok());
        assert!(work.recheck(stamp).is_err());
        drop(completed);
        assert!(f.owned.exists());
        f.assert_originals();
    }
}
