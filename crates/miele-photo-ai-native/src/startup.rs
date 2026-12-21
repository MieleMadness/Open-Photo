//! Optional bounded setup after bundle verification and environment creation.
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
