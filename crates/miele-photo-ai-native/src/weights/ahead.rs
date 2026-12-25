//! Brings the mapped text weights into memory ahead of the first query. The
//! runtime maps them from the verified file, and the first use of every 4 KiB
//! page interrupts the encoder. A helper thread takes most of those interruptions.
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, OnceLock,
    },
    thread::JoinHandle,
};

const PAGE: usize = 4096;
/// Ask for a stop once per this many pages, 1 MiB.
const STEP: usize = 256;

/// Address and length of the weights of one session, once a kernel has seen them.
#[derive(Clone, Default)]
pub(crate) struct Mapped(Arc<OnceLock<(usize, usize)>>);
impl Mapped {
    pub(super) fn record(&self, bytes: &[u8]) {
        let _ = self.0.set((bytes.as_ptr() as usize, bytes.len()));
    }
    #[cfg(any(test, feature = "diagnostics"))]
    pub(super) fn is(&self, bytes: &[u8]) -> bool {
        self.0.get() == Some(&(bytes.as_ptr() as usize, bytes.len()))
    }
    /// None if there is nothing to read or no thread. The first query then reads
    /// every page itself.
    ///
    /// # Safety
    /// The session that owns the weights must outlive the returned value.
    pub(crate) unsafe fn read_ahead(&self) -> Option<ReadAhead> {
        let &(address, length) = self.0.get()?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::Builder::new()
            .name("query-weights".into())
            .spawn(move || {
                // SAFETY: the owner keeps the weights until this thread is joined.
                let bytes = unsafe { std::slice::from_raw_parts(address as *const u8, length) };
                touch(bytes, &stopped);
            })
            .ok()?;
        Some(ReadAhead {
            stop,
            thread: Some(thread),
        })
    }
}

/// Never detached. Dropping it stops the thread and waits for it.
pub(crate) struct ReadAhead {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
impl Drop for ReadAhead {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Reads one byte of every page in order. Returns the number of pages.
fn touch(bytes: &[u8], stop: &AtomicBool) -> usize {
    let mut pages = 0;
    for part in bytes.chunks(PAGE * STEP) {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        for page in part.chunks(PAGE) {
            std::hint::black_box(page[0]);
            pages += 1;
        }
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_read_until_the_owner_stops() {
        let bytes = vec![1; PAGE * STEP * 2 + 1];
        assert_eq!(touch(&bytes, &AtomicBool::new(false)), STEP * 2 + 1);
        assert_eq!(touch(&bytes, &AtomicBool::new(true)), 0);
        assert_eq!(touch(&[], &AtomicBool::new(false)), 0);
    }

    #[test]
    fn only_recorded_weights_are_read_and_the_thread_ends_with_its_owner() {
        let mapped = Mapped::default();
        // SAFETY: nothing was recorded.
        assert!(unsafe { mapped.read_ahead() }.is_none());
        let bytes = vec![1; PAGE * STEP * 4];
        mapped.record(&bytes);
        assert!(mapped.is(&bytes) && !mapped.is(&bytes[1..]));
        // SAFETY: `bytes` is dropped after the thread was joined.
        let ahead = unsafe { mapped.read_ahead() }.unwrap();
        let stop = ahead.stop.clone();
        drop(ahead);
        assert!(
            stop.load(Ordering::Relaxed),
            "asked to stop, not only joined"
        );
        // The thread held the only other reference.
        assert_eq!(Arc::strong_count(&stop), 1);
    }
}
