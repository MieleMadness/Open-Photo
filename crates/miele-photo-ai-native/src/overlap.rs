//! Overlapped setup of a text-only session. Two helper threads take work that
//! does not depend on the text weights. They are stopped and joined before the
//! load returns, also after a cancellation, an error or a panic.
use super::{
    startup::{measure, Loaded},
    tokenizer, verify_file, Artifact, Checkpoint, Manifest, VerifiedFile,
};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, RecvTimeoutError},
        Arc,
    },
    thread::JoinHandle,
    time::Duration,
};

const TOKENIZER: &str = "tokenizer.json";
/// Verified like every other file, but never read by a typed search.
const IMAGE_WEIGHTS: &str = "onnx/vision_encoder_quantized.onnx_data";
const STOPPED: &str = "Gemma load stopped";
/// How often the owner asks its host while it waits for a helper.
const POLL: Duration = Duration::from_millis(5);

pub(super) fn on_helper(path: &str) -> bool {
    matches!(path, TOKENIZER | IMAGE_WEIGHTS)
}

pub(super) fn stopped(stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Relaxed) {
        Err(STOPPED.into())
    } else {
        Ok(())
    }
}

/// Never detached. Dropping it asks every thread to stop, then waits for them.
#[derive(Default)]
struct Threads {
    stop: Arc<AtomicBool>,
    running: Vec<JoinHandle<()>>,
}
impl Threads {
    fn start(&mut self, work: impl FnOnce(&Arc<AtomicBool>) + Send + 'static) -> Option<()> {
        let stop = self.stop.clone();
        let thread = std::thread::Builder::new()
            .name("query-model-load".into())
            .spawn(move || work(&stop))
            .ok()?;
        self.running.push(thread);
        Some(())
    }
}
impl Drop for Threads {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for thread in self.running.drain(..) {
            // A panic already closed the channel, which the owner reports.
            let _ = thread.join();
        }
    }
}

fn receive<T>(
    results: &Receiver<Result<T, String>>,
    mut check: impl FnMut() -> Result<(), String>,
) -> Result<T, String> {
    loop {
        match results.recv_timeout(POLL) {
            Ok(result) => return result,
            Err(RecvTimeoutError::Timeout) => check()?,
            Err(RecvTimeoutError::Disconnected) => {
                return Err("Gemma load helper stopped unexpectedly".into())
            }
        }
    }
}

pub(super) struct Helpers {
    images: Receiver<Result<VerifiedFile, String>>,
    tokenizer: Receiver<Result<VerifiedFile, String>>,
    parsing: Parsing,
}
/// The tokenizer file has passed verification and its bytes are being parsed.
pub(super) struct Parsing {
    result: Receiver<Result<Loaded<tokenizers::Tokenizer>, String>>,
    threads: Threads,
}

impl Helpers {
    /// None when the load should stay on the calling thread.
    pub(super) fn start(root: &Path, manifest: &Manifest, hold: bool) -> Option<Self> {
        if std::thread::available_parallelism().map_or(1, usize::from) < 4 {
            return None;
        }
        let entry = |path: &str| manifest.files.iter().find(|f| f.path == path).cloned();
        let (tokenizer_file, image_file) = (entry(TOKENIZER)?, entry(IMAGE_WEIGHTS)?);
        let verify =
            move |root: &Path, entry: &Artifact, copy: Option<&mut Vec<u8>>, stop: &AtomicBool| {
                let size = usize::try_from(entry.bytes).map_err(|_| "Gemma file too large")?;
                verify_file(
                    root,
                    entry,
                    hold,
                    copy.map(|bytes| (bytes, size)),
                    #[cfg(feature = "diagnostics")]
                    true,
                    &mut |_: Checkpoint| stopped(stop),
                )
            };
        let mut threads = Threads::default();
        let (checked, images) = channel();
        let folder = root.to_path_buf();
        threads.start(move |stop| {
            let _ = checked.send(verify(&folder, &image_file, None, stop));
        })?;
        let (checked, tokenizer) = channel();
        let (parsed, result) = channel();
        let folder = root.to_path_buf();
        threads.start(move |stop| {
            let mut bytes = Vec::new();
            let file = verify(&folder, &tokenizer_file, Some(&mut bytes), stop);
            let passed = file.is_ok();
            // Only bytes that match the pinned checksum are ever parsed.
            if checked.send(file).is_ok() && passed {
                let _ = parsed.send(measure(|| tokenizer::load_until(bytes, stop.clone())));
            }
        })?;
        Some(Self {
            images,
            tokenizer,
            parsing: Parsing { result, threads },
        })
    }

    /// Waits until both files have passed, and adds them in manifest order.
    pub(super) fn verified(
        self,
        files: &mut Vec<VerifiedFile>,
        check: &mut impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Parsing, String> {
        let mut wait = |results: &Receiver<_>| receive(results, || check(Checkpoint::ArtifactRead));
        let tokenizer = wait(&self.tokenizer)?;
        let images = wait(&self.images)?;
        // The tokenizer follows the five small settings files. The image weights
        // are last.
        files.insert(files.len().min(5), tokenizer);
        files.push(images);
        Ok(self.parsing)
    }
}
impl Parsing {
    /// One helper has ended, so another one keeps the load at four threads.
    pub(super) fn one_helper_ended(&self) -> bool {
        self.threads.running.iter().any(JoinHandle::is_finished)
    }
    pub(super) fn finish(
        self,
        check: &mut impl FnMut(Checkpoint) -> Result<(), String>,
    ) -> Result<Loaded<tokenizers::Tokenizer>, String> {
        receive(&self.result, || check(Checkpoint::LoadTokenizer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn dropped_threads_are_all_stopped_before_any_is_joined() {
        let ended = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let stopping = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut threads = Threads::default();
        for _ in 0..2 {
            let (seen, stopping) = (ended.clone(), stopping.clone());
            threads
                .start(move |stop| {
                    while stopped(stop).is_ok() {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    // Stays alone if it is joined before the other is stopped. The
                    // wait has a limit, so the test fails then instead of hanging.
                    stopping.fetch_add(1, Ordering::SeqCst);
                    let start = Instant::now();
                    while stopping.load(Ordering::SeqCst) < 2 {
                        if start.elapsed() > Duration::from_secs(30) {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    seen.fetch_add(1, Ordering::SeqCst);
                })
                .unwrap();
        }
        drop(threads);
        assert_eq!(ended.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_replacement_is_allowed_only_after_a_helper_has_ended() {
        let mut threads = Threads::default();
        let (end, ended) = channel::<()>();
        threads
            .start(move |stop| {
                while stopped(stop).is_ok() && ended.try_recv().is_err() {
                    std::thread::sleep(Duration::from_millis(1));
                }
            })
            .unwrap();
        let (_, result) = channel();
        let parsing = Parsing { result, threads };
        assert!(!parsing.one_helper_ended());
        end.send(()).unwrap();
        let start = Instant::now();
        while !parsing.one_helper_ended() {
            assert!(start.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn waiting_reports_results_cancellation_and_a_lost_helper() {
        let (send, results) = channel();
        send.send(Ok(4)).unwrap();
        assert_eq!(receive(&results, || panic!("already there")), Ok(4));
        let start = Instant::now();
        let cancelled = receive::<i32>(&results, || Err("cancelled".into()));
        assert_eq!(cancelled.unwrap_err(), "cancelled");
        assert!(start.elapsed() < Duration::from_secs(5));
        drop(send);
        assert!(receive(&results, || Ok(())).unwrap_err().contains("helper"));
    }

    #[test]
    fn helper_files_keep_their_place_in_the_manifest() {
        let paths: Vec<_> = crate::pinned_manifest()
            .files
            .into_iter()
            .map(|file| file.path)
            .collect();
        assert_eq!(paths[5], TOKENIZER);
        assert_eq!(paths.last().unwrap(), IMAGE_WEIGHTS);
        assert_eq!(paths.iter().filter(|path| on_helper(path)).count(), 2);
    }
}
