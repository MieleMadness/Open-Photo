//! Native workspace admission and final revalidation for measured/cached audio.
use super::*;
use crate::{
    audio_waveform::{self, WaveformJobs},
    waveform_cache,
};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
struct Window {
    offset: f64,
    duration: f64,
}
struct Receipt {
    workspace: String,
    project: String,
    asset: String,
    revision: u64,
    document: Vec<u8>,
    root: PathBuf,
    path: PathBuf,
    source: video_sequence::AudioSource,
    offset: f64,
    duration: f64,
}
impl Receipt {
    fn prepare(
        settings: &Connection,
        projects: &Connection,
        workspace: &str,
        id: &str,
        asset_id: &str,
        revision: u64,
        window: Window,
    ) -> Result<Self, String> {
        let Window { offset, duration } = window;
        audio_waveform::validate_range(offset, duration)?;
        let roots = user_data::workspace_roots_from(settings, workspace)?;
        let record = read(projects, workspace, id)?;
        if record.revision != revision {
            return Err("Project changed; reopen before generating the waveform".into());
        }
        let source = record
            .project
            .audio_sources
            .iter()
            .find(|a| a.id == asset_id)
            .ok_or("Choose an imported standalone audio source")?
            .clone();
        if offset + duration > source.info.duration_seconds + 0.000001 {
            return Err("Waveform selection is outside the original audio".into());
        }
        let root = registered_root(
            &roots,
            record
                .bindings
                .get(asset_id)
                .ok_or("Relink this project's original audio")?,
        )?;
        let path = video_probe::safe_audio_path(
            root.to_str().ok_or("Unsupported source path")?,
            &root.join(&source.relative_path).to_string_lossy(),
        )?;
        if crate::vault::excluded_path(&path) {
            return Err("Private vault media cannot be measured by ordinary waveform jobs".into());
        }
        let document =
            serde_json::to_vec(&(&record.project, &record.bindings)).map_err(|e| e.to_string())?;
        Ok(Self {
            workspace: workspace.into(),
            project: id.into(),
            asset: asset_id.into(),
            revision,
            document,
            root,
            path,
            source,
            offset,
            duration,
        })
    }
    fn verify(&self, settings: &Connection, projects: &Connection) -> Result<(), String> {
        let current = Self::prepare(
            settings,
            projects,
            &self.workspace,
            &self.project,
            &self.asset,
            self.revision,
            Window {
                offset: self.offset,
                duration: self.duration,
            },
        )?;
        if current.document != self.document
            || current.root != self.root
            || current.path != self.path
        {
            return Err("Waveform source or workspace changed".into());
        }
        Ok(())
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn workspace_audio_waveform(
    app: tauri::AppHandle,
    jobs: tauri::State<'_, WaveformJobs>,
    job_id: String,
    workspace_id: String,
    id: String,
    asset_id: String,
    expected_revision: u64,
    source_in_seconds: f64,
    duration_seconds: f64,
) -> Result<Vec<u8>, String> {
    let lease = jobs.claim(&job_id)?;
    let engine = video_engine::directory(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = lease.wait()?;
        let receipt = Receipt::prepare(
            &user_data::database()?,
            &database()?,
            &workspace_id,
            &id,
            &asset_id,
            expected_revision,
            Window {
                offset: source_in_seconds,
                duration: duration_seconds,
            },
        )?;
        #[cfg(not(windows))]
        return Err("Verified audio waveform decoding requires Windows".into());
        #[cfg(windows)]
        {
            let pin = crate::crossfade_windows_guard::PinnedMedia::acquire(
                &[(&receipt.path, receipt.source.bytes, &receipt.source.sha256)],
                || lease.cancelled(),
            )?;
            let authorize = || -> Result<(), String> {
                if lease.cancelled() {
                    return Err("Waveform measurement cancelled".into());
                }
                // Reopen native databases: a replaced database must not leave an old connection authoritative.
                receipt.verify(&user_data::database()?, &database()?)?;
                pin.verify_paths(&[&receipt.path])
            };
            let last = Cell::new(Instant::now());
            let invalid = Cell::new(false);
            let cancelled = || {
                if lease.cancelled() || invalid.get() {
                    return true;
                }
                if last.get().elapsed() >= Duration::from_millis(250) {
                    last.set(Instant::now());
                    if authorize().is_err() {
                        invalid.set(true);
                        return true;
                    }
                }
                false
            };
            let key = waveform_cache::key(
                &format!(
                    "{}:{}",
                    receipt.source.sha256,
                    receipt.path.to_string_lossy()
                ),
                receipt.source.bytes,
                receipt.source.info.stream,
                source_in_seconds,
                duration_seconds,
            );
            let cache = waveform_cache::Cache::default_location();
            waveform_cache::measure(
                cache.as_ref(),
                &key,
                || {
                    audio_waveform::decode(
                        &engine,
                        &receipt.path,
                        receipt.source.info.stream,
                        source_in_seconds,
                        duration_seconds,
                        cancelled,
                    )
                },
                authorize,
            )
        }
    })
    .await
    .map_err(|_| "Waveform worker stopped; audio editing still works".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receipts_refuse_stale_documents_revocation_and_changed_sources_even_with_warm_cache() {
        let (root, mut record) = super::super::tests::fixture();
        let projects = super::super::tests::db();
        let settings = Connection::open_in_memory().unwrap();
        settings
            .execute_batch("CREATE TABLE user_data(key TEXT PRIMARY KEY,value TEXT NOT NULL)")
            .unwrap();
        let workspaces =
            serde_json::json!([{"id":"one","roots":[root.to_string_lossy()]}]).to_string();
        settings
            .execute(
                "INSERT INTO user_data VALUES('openphoto.workspaces',?1)",
                [&workspaces],
            )
            .unwrap();
        let audio = root.join("original.wav");
        fs::write(&audio, b"synthetic original audio").unwrap();
        let (bytes, hash) = video_project::fingerprint(&audio, || false).unwrap();
        let asset = video_project::id();
        record
            .project
            .audio_sources
            .push(video_sequence::AudioSource {
                id: asset.clone(),
                relative_path: "original.wav".into(),
                sha256: hash,
                bytes,
                info: video_probe::AudioOnlyInfo {
                    duration_seconds: 300.0,
                    stream: 0,
                    codec: "pcm_s16le".into(),
                    channels: 1,
                    sample_rate: 8000,
                },
            });
        record
            .bindings
            .insert(asset.clone(), root.to_string_lossy().into_owned());
        store(&projects, "one", &record.project, &record.bindings, None).unwrap();
        let id = &record.project.id;
        let receipt = Receipt::prepare(
            &settings,
            &projects,
            "one",
            id,
            &asset,
            1,
            Window {
                offset: 0.0,
                duration: 300.0,
            },
        )
        .unwrap();
        assert!(Receipt::prepare(
            &settings,
            &projects,
            "one",
            id,
            &asset,
            2,
            Window {
                offset: 0.0,
                duration: 300.0
            }
        )
        .is_err());
        assert!(Receipt::prepare(
            &settings,
            &projects,
            "other",
            id,
            &asset,
            1,
            Window {
                offset: 0.0,
                duration: 300.0
            }
        )
        .is_err());
        let cache = waveform_cache::Cache::open(root.join("cache")).unwrap();
        let key = waveform_cache::key(&receipt.source.sha256, bytes, 0, 0.0, 300.0);
        waveform_cache::measure(
            Some(&cache),
            &key,
            || Ok(vec![10; 64]),
            || receipt.verify(&settings, &projects),
        )
        .unwrap();
        let mut changed = record.project.clone();
        changed.title = "same revision, different document".into();
        projects
            .execute(
                "UPDATE workspace_video_projects SET data=?1 WHERE id=?2",
                params![serde_json::to_string(&changed).unwrap(), id],
            )
            .unwrap();
        assert!(waveform_cache::measure(
            Some(&cache),
            &key,
            || panic!("must not decode revoked cache"),
            || receipt.verify(&settings, &projects)
        )
        .is_err());
        projects
            .execute(
                "UPDATE workspace_video_projects SET data=?1 WHERE id=?2",
                params![serde_json::to_string(&record.project).unwrap(), id],
            )
            .unwrap();
        settings
            .execute("UPDATE user_data SET value='[]'", [])
            .unwrap();
        assert!(receipt.verify(&settings, &projects).is_err());
        settings
            .execute("UPDATE user_data SET value=?1", [workspaces])
            .unwrap();
        #[cfg(windows)]
        {
            let pin = crate::crossfade_windows_guard::PinnedMedia::acquire(
                &[(&audio, bytes, &receipt.source.sha256)],
                || false,
            )
            .unwrap();
            assert!(pin.verify_paths(&[&audio]).is_ok());
            assert!(std::fs::OpenOptions::new()
                .write(true)
                .open(&audio)
                .is_err());
            drop(pin);
            fs::write(&audio, vec![0; bytes as usize]).unwrap();
            assert!(crate::crossfade_windows_guard::PinnedMedia::acquire(
                &[(&audio, bytes, &receipt.source.sha256)],
                || false
            )
            .is_err());
        }
        drop(cache);
        fs::remove_dir_all(root).unwrap();
    }
}
