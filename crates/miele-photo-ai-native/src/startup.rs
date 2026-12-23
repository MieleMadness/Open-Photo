//! Diagnostic startup timings and optional bounded setup after verification.
use super::Checkpoint;

pub(super) struct Loaded<T> {
    pub value: T,
    #[cfg(feature = "diagnostics")]
    pub ms: u128,
}

// Durations can overlap. They describe the individual components, not a
// partition of wall time when a host opts into parallel setup.
pub(super) fn measure<T>(load: impl FnOnce() -> Result<T, String>) -> Result<Loaded<T>, String> {
    #[cfg(feature = "diagnostics")]
    let start = std::time::Instant::now();
    let value = load()?;
    Ok(Loaded {
        value,
        #[cfg(feature = "diagnostics")]
        ms: start.elapsed().as_millis(),
    })
}

// Keep the host callback on its owning thread. Check all three permissions
// before starting any work. Never detach a loader from the session lease.
pub(super) fn parallel<T: Send, V: Send, K>(
    check: &mut impl FnMut(Checkpoint) -> Result<(), String>,
    text: impl Fn() -> Result<T, String> + Sync,
    vision: impl Fn() -> Result<V, String> + Sync,
    tokenizer: impl FnOnce() -> Result<K, String>,
) -> Result<(T, V, K), String> {
    check(Checkpoint::LoadText)?;
    check(Checkpoint::LoadVision)?;
    check(Checkpoint::LoadTokenizer)?;
    std::thread::scope(|scope| {
        let a = std::thread::Builder::new().spawn_scoped(scope, &text);
        let b = std::thread::Builder::new().spawn_scoped(scope, &vision);
        let tokens = tokenizer();
        // If a helper thread is unavailable, perform that step locally.
        // Collect both results before returning any error.
        let text = finish(a, &text);
        let vision = finish(b, &vision);
        Ok((text?, vision?, tokens?))
    })
}

fn finish<T>(
    thread: std::io::Result<std::thread::ScopedJoinHandle<'_, Result<T, String>>>,
    local: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    match thread {
        Ok(handle) => handle.join().map_err(|_| "CPU model loader panicked")?,
        Err(_) => local(),
    }
}

// The profile is per load, in compiled manifest order. It never includes a
// host path, member name, digest or input data. Accumulate before rounding.
#[cfg(feature = "diagnostics")]
pub(super) mod verification {
    use std::time::{Duration, Instant};

    #[derive(serde::Serialize)]
    pub(crate) struct Profile {
        pub(crate) wall_us: u128,
        other_us: u128,
        artifacts: Vec<Artifact>,
    }

    impl Profile {
        pub(crate) fn new(wall: Duration, artifacts: Vec<Artifact>) -> Self {
            let wall_us = wall.as_micros();
            let files = artifacts.iter().map(|a| a.wall_us).sum();
            Self {
                wall_us,
                other_us: wall_us.saturating_sub(files),
                artifacts,
            }
        }
    }

    #[derive(serde::Serialize)]
    pub(crate) struct Artifact {
        bytes: u64,
        captured_bytes: usize,
        wall_us: u128,
        read_us: u128,
        hash_us: u128,
        other_us: u128,
        check_us: u128,
        max_check_us: u128,
        path_us: u128,
        open_us: u128,
        capture_us: u128,
        close_us: u128,
        max_read_us: u128,
        max_read_offset: u64,
    }

    #[derive(Default)]
    pub(crate) struct Span {
        total: Duration,
        longest: Duration,
    }

    impl Span {
        pub(crate) fn record(&mut self, elapsed: Duration) {
            self.total += elapsed;
            self.longest = self.longest.max(elapsed);
        }
    }

    pub(crate) struct Timer {
        start: Instant,
        read: Duration,
        pub(crate) hash: Duration,
        pub(crate) check: Span,
        pub(crate) path: Span,
        pub(crate) open: Span,
        pub(crate) capture: Span,
        pub(crate) close: Span,
        max_read: Duration,
        max_read_offset: u64,
    }

    impl Timer {
        pub(crate) fn new() -> Self {
            Self {
                start: Instant::now(),
                read: Duration::ZERO,
                hash: Duration::ZERO,
                check: Span::default(),
                path: Span::default(),
                open: Span::default(),
                capture: Span::default(),
                close: Span::default(),
                max_read: Duration::ZERO,
                max_read_offset: 0,
            }
        }

        pub(crate) fn record_read(&mut self, elapsed: Duration, offset: u64) {
            self.read += elapsed;
            if elapsed > self.max_read {
                self.max_read = elapsed;
                self.max_read_offset = offset;
            }
        }

        pub(crate) fn finish(self, bytes: u64, captured_bytes: usize) -> Artifact {
            let wall_us = self.start.elapsed().as_micros();
            let read_us = self.read.as_micros();
            let hash_us = self.hash.as_micros();
            Artifact {
                bytes,
                captured_bytes,
                wall_us,
                read_us,
                hash_us,
                other_us: wall_us.saturating_sub(read_us + hash_us),
                check_us: self.check.total.as_micros(),
                path_us: self.path.total.as_micros(),
                open_us: self.open.total.as_micros(),
                capture_us: self.capture.total.as_micros(),
                close_us: self.close.total.as_micros(),
                max_check_us: self.check.longest.as_micros(),
                max_read_us: self.max_read.as_micros(),
                max_read_offset: self.max_read_offset,
            }
        }
    }

    #[test]
    fn read_durations_accumulate_before_rounding_and_keep_first_maximum() {
        let mut timer = Timer::new();
        timer.record_read(Duration::from_nanos(800), 0);
        timer.record_read(Duration::from_nanos(1_750), 64);
        timer.record_read(Duration::from_nanos(1_750), 128);
        let artifact = timer.finish(192, 0);
        assert_eq!(artifact.read_us, 4);
        assert_eq!(artifact.max_read_us, 1);
        assert_eq!(artifact.max_read_offset, 64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn cancellation_at_any_admission_prevents_all_construction() {
        let calls = AtomicUsize::new(0);
        let build = || Ok(calls.fetch_add(1, Ordering::SeqCst));
        for stop in [
            Checkpoint::LoadText,
            Checkpoint::LoadVision,
            Checkpoint::LoadTokenizer,
        ] {
            let result = parallel(
                &mut |p| {
                    if p == stop {
                        Err("stop".into())
                    } else {
                        Ok(())
                    }
                },
                build,
                build,
                build,
            );
            assert_eq!(result.unwrap_err(), "stop");
        }
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }
    #[test]
    fn failure_waits_for_every_component_and_preserves_error_order() {
        let calls = AtomicUsize::new(0);
        let build = || Ok(calls.fetch_add(1, Ordering::SeqCst));
        let result = parallel(
            &mut |_| Ok(()),
            || Err::<(), _>("text".into()),
            build,
            build,
        );
        assert_eq!(result.unwrap_err(), "text");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(
            finish(Err(std::io::Error::other("thread unavailable")), || Ok(4)),
            Ok(4)
        );
    }
}
