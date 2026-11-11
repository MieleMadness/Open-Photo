//! Cancellable, bounded audio measurement. Never collects full decoded PCM.
use std::{
    collections::HashMap,
    io::Read,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, Weak,
    },
    time::{Duration, Instant},
};

pub(crate) const COLUMNS: usize = 64;
const RATE: u64 = 8000;
pub(crate) const MAX_SECONDS: f64 = 7200.0;
const CANCELLED: &str = "Waveform measurement cancelled or superseded";
struct Job {
    cancel: AtomicBool,
    claimed: AtomicBool,
    created: Instant,
}
struct Inner {
    jobs: Mutex<HashMap<String, Arc<Job>>>,
    gate: Arc<tokio::sync::Semaphore>,
}
#[derive(Clone)]
pub struct WaveformJobs {
    inner: Arc<Inner>,
}
impl Default for WaveformJobs {
    fn default() -> Self {
        Self {
            inner: Arc::new(Inner {
                jobs: Mutex::new(HashMap::new()),
                gate: Arc::new(tokio::sync::Semaphore::new(1)),
            }),
        }
    }
}
pub(crate) struct Lease {
    id: String,
    job: Arc<Job>,
    owner: Weak<Inner>,
    gate: Arc<tokio::sync::Semaphore>,
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(owner) = self.owner.upgrade() {
            if let Ok(mut jobs) = owner.jobs.lock() {
                jobs.remove(&self.id);
            }
        }
    }
}
impl Lease {
    pub(crate) fn cancelled(&self) -> bool {
        self.job.cancel.load(Ordering::SeqCst)
    }
    pub(crate) fn wait(&self) -> Result<tokio::sync::OwnedSemaphorePermit, String> {
        loop {
            if self.cancelled() {
                return Err(CANCELLED.into());
            }
            if let Ok(permit) = self.gate.clone().try_acquire_owned() {
                return Ok(permit);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
impl WaveformJobs {
    pub(crate) fn begin(&self) -> Result<String, String> {
        let mut jobs = self
            .inner
            .jobs
            .lock()
            .map_err(|_| "Waveform worker unavailable")?;
        jobs.retain(|_, j| {
            j.claimed.load(Ordering::SeqCst) || j.created.elapsed() < Duration::from_secs(30)
        });
        if jobs.len() >= 32 {
            return Err("Too many waveform measurements are pending".into());
        }
        let id = crate::video_project::id();
        jobs.insert(
            id.clone(),
            Arc::new(Job {
                cancel: AtomicBool::new(false),
                claimed: AtomicBool::new(false),
                created: Instant::now(),
            }),
        );
        Ok(id)
    }
    pub(crate) fn claim(&self, id: &str) -> Result<Lease, String> {
        let jobs = self
            .inner
            .jobs
            .lock()
            .map_err(|_| "Waveform worker unavailable")?;
        let job = jobs.get(id).ok_or(CANCELLED)?.clone();
        if job.claimed.swap(true, Ordering::SeqCst) || job.cancel.load(Ordering::SeqCst) {
            return Err(CANCELLED.into());
        }
        Ok(Lease {
            id: id.into(),
            job,
            owner: Arc::downgrade(&self.inner),
            gate: self.inner.gate.clone(),
        })
    }
    fn cancel(&self, id: &str) {
        if let Ok(mut jobs) = self.inner.jobs.lock() {
            if let Some(job) = jobs.remove(id) {
                job.cancel.store(true, Ordering::SeqCst);
            }
        }
    }
    pub(crate) fn cancel_all(&self) {
        if let Ok(mut jobs) = self.inner.jobs.lock() {
            for (_, job) in jobs.drain() {
                job.cancel.store(true, Ordering::SeqCst);
            }
        }
    }
}
#[tauri::command]
pub fn start_audio_waveform(jobs: tauri::State<'_, WaveformJobs>) -> Result<String, String> {
    jobs.begin()
}
#[tauri::command]
pub fn cancel_audio_waveform(jobs: tauri::State<'_, WaveformJobs>, job_id: String) {
    jobs.cancel(&job_id);
}

pub(crate) fn validate_range(offset: f64, duration: f64) -> Result<(), String> {
    if !offset.is_finite()
        || offset < 0.0
        || !duration.is_finite()
        || !(0.04..=MAX_SECONDS).contains(&duration)
    {
        return Err("Waveform selection is outside the supported project range".into());
    }
    Ok(())
}
/// Normalize against requested timeline duration; short decoder tails remain silence.
fn stream_peaks(
    mut reader: impl Read,
    duration: f64,
    overflow: Arc<AtomicBool>,
) -> Result<Vec<u8>, String> {
    validate_range(0.0, duration)?;
    let expected = (duration * RATE as f64).round() as u64;
    let mut peaks = vec![0; COLUMNS];
    let mut buffer = [0; 8192];
    let mut pending = None;
    let mut samples = 0u64;
    loop {
        let count = reader.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        for &byte in &buffer[..count] {
            if let Some(first) = pending.take() {
                if samples >= expected + 16 {
                    overflow.store(true, Ordering::Release);
                    return Err("Waveform decoder exceeded its sample budget".into());
                }
                let value = (i16::from_le_bytes([first, byte]) as i32).unsigned_abs();
                let column = (samples.saturating_mul(COLUMNS as u64) / expected)
                    .min(COLUMNS as u64 - 1) as usize;
                peaks[column] = peaks[column].max(((value * 100) / 32768).min(100) as u8);
                samples += 1;
            } else {
                pending = Some(byte);
            }
        }
    }
    if samples == 0
        || pending.is_some()
        || samples.saturating_add((RATE / 4).min(expected / 10)) < expected
    {
        return Err("Waveform decoder returned incomplete samples".into());
    }
    Ok(peaks)
}
pub(crate) fn decode(
    engine: &Path,
    source: &Path,
    stream: usize,
    offset: f64,
    duration: f64,
    cancel: impl Fn() -> bool,
) -> Result<Vec<u8>, String> {
    validate_range(offset, duration)?;
    let ffmpeg = crate::video_engine::tool(engine, "ffmpeg")?;
    let offset = format!("{offset:.6}");
    let duration_text = format!("{duration:.6}");
    let stream = format!("0:{stream}");
    let args = [
        "-nostdin".as_ref(),
        "-v".as_ref(),
        "error".as_ref(),
        "-threads".as_ref(),
        "1".as_ref(),
        "-protocol_whitelist".as_ref(),
        "file,pipe".as_ref(),
        "-format_whitelist".as_ref(),
        "mp3,wav,flac,mov".as_ref(),
        "-ss".as_ref(),
        offset.as_ref(),
        "-i".as_ref(),
        source.as_os_str(),
        "-map".as_ref(),
        stream.as_ref(),
        "-t".as_ref(),
        duration_text.as_ref(),
        "-ac".as_ref(),
        "1".as_ref(),
        "-ar".as_ref(),
        "8000".as_ref(),
        "-f".as_ref(),
        "s16le".as_ref(),
        "pipe:1".as_ref(),
    ];
    crate::video_engine::run_reader(
        &ffmpeg,
        &args,
        Duration::from_secs(120),
        cancel,
        move |reader, overflow| stream_peaks(reader, duration, overflow),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_before_claim_and_obsolete_ids_cannot_affect_replacements() {
        let jobs = WaveformJobs::default();
        let first = jobs.begin().unwrap();
        jobs.cancel(&first);
        assert!(jobs.claim(&first).is_err());
        let next = jobs.begin().unwrap();
        let lease = jobs.claim(&next).unwrap();
        assert!(jobs.claim(&next).is_err());
        jobs.cancel(&first);
        assert!(!lease.cancelled());
        jobs.cancel_all();
        assert!(lease.cancelled());
    }
    #[test]
    fn queued_work_cancels_and_completion_releases_registry() {
        let jobs = WaveformJobs::default();
        let id = jobs.begin().unwrap();
        let lease = jobs.claim(&id).unwrap();
        let permit = lease.wait().unwrap();
        let next = jobs.begin().unwrap();
        let queued = jobs.claim(&next).unwrap();
        jobs.cancel(&next);
        assert!(queued.wait().is_err());
        drop(permit);
        drop(lease);
        assert!(jobs.claim(&id).is_err());
    }
    #[test]
    fn cancellation_acknowledgement_does_not_release_an_active_worker_permit() {
        let jobs = WaveformJobs::default();
        let first = jobs.begin().unwrap();
        let running = jobs.claim(&first).unwrap();
        let permit = running.wait().unwrap();
        jobs.cancel(&first);
        assert!(running.cancelled());
        assert!(jobs.claim(&first).is_err());
        let next = jobs.begin().unwrap();
        let queued = jobs.claim(&next).unwrap();
        assert!(!queued.cancelled());
        // Cancellation removes the control record, not the running worker's semaphore ownership.
        assert!(jobs.inner.gate.clone().try_acquire_owned().is_err());
        drop(running);
        assert!(jobs.inner.gate.clone().try_acquire_owned().is_err());
        jobs.cancel(&first);
        assert!(!queued.cancelled());
        drop(permit);
        let next_permit = queued.wait().unwrap();
        drop(next_permit);
        drop(queued);
        assert!(jobs.claim(&next).is_err());
    }
    #[test]
    fn streaming_handles_odd_reads_full_duration_and_budget() {
        struct OneByte(std::io::Cursor<Vec<u8>>);
        impl Read for OneByte {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                self.0.read(&mut b[..1])
            }
        }
        let mut pcm = vec![0; 8000 * 2];
        pcm[15998..].copy_from_slice(&i16::MIN.to_le_bytes());
        let result = stream_peaks(
            OneByte(std::io::Cursor::new(pcm)),
            1.0,
            Arc::new(AtomicBool::new(false)),
        )
        .unwrap();
        assert_eq!(result[63], 100);
        assert_eq!(result[0], 0);
        assert!(stream_peaks(&[0u8][..], 1.0, Arc::new(AtomicBool::new(false))).is_err());
        let overflow = Arc::new(AtomicBool::new(false));
        assert!(stream_peaks(&vec![0; 8000 * 2][..], 0.04, overflow.clone()).is_err());
        assert!(overflow.load(Ordering::Acquire));
        assert!(validate_range(0.0, 7200.0).is_ok());
        assert!(validate_range(0.0, 7200.1).is_err());
    }
    #[test]
    fn full_selection_measures_the_end_beyond_the_old_two_minute_boundary() {
        let mut pcm = vec![0; 129 * 8000 * 2];
        let end = pcm.len() - 2;
        pcm[end..].copy_from_slice(&i16::MIN.to_le_bytes());
        let peaks = stream_peaks(&pcm[..], 129.0, Arc::new(AtomicBool::new(false))).unwrap();
        assert_eq!(peaks[63], 100);
        assert_eq!(peaks[0], 0);
    }
    #[test]
    fn real_decoder_streams_short_audio_and_leaves_original_bytes_unchanged() {
        let root = std::env::temp_dir().join(format!(
            "openphoto-waveform-decode-{}",
            crate::video_project::id()
        ));
        std::fs::create_dir(&root).unwrap();
        let source = root.join("short.wav");
        let count = 16000u32;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + count * 2).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(8000u32.to_le_bytes());
        wav.extend(16000u32.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((count * 2).to_le_bytes());
        for index in 0..count {
            wav.extend(if index > 12000 { i16::MAX } else { 0 }.to_le_bytes());
        }
        std::fs::write(&source, &wav).unwrap();
        let engine =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/video-engine");
        let peaks = decode(&engine, &source, 0, 0.5, 1.5, || false).unwrap();
        assert_eq!(peaks.len(), 64);
        assert_eq!(peaks[0], 0);
        assert!(peaks[63] > 90);
        assert_eq!(std::fs::read(&source).unwrap(), wav);
        assert!(decode(&engine, &source, 0, 0.0, 2.0, || true).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
