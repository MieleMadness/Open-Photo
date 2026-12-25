//! Brings the mapped text weights into memory ahead of the first query. The first
//! use of every 4 KiB page interrupts the encoder. A helper thread takes most of
//! those interruptions. It shares ownership of the memory it reads.
use crate::held::Mapping;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::JoinHandle,
};

const PAGE: usize = 4096;
/// Ask for a stop once per this many pages, 1 MiB.
const STEP: usize = 256;

/// Never detached. Dropping it stops the thread and waits for it.
pub(crate) struct ReadAhead {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
impl ReadAhead {
    /// None if there is no thread. The first query then reads every page itself.
    pub(crate) fn start(weights: Arc<Mapping>) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::Builder::new()
            .name("query-weights".into())
            .spawn(move || {
                touch(weights.bytes(), &stopped);
            })
            .ok()?;
        Some(Self {
            stop,
            thread: Some(thread),
        })
    }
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

    #[cfg(windows)]
    #[test]
    fn the_thread_owns_what_it_reads_and_ends_with_its_owner() {
        let file = crate::held::Generated::new("ahead", &[1; 1 << 20]);
        let weights = Arc::new(Mapping::new(&file.held(), 4097, 1_000_000).unwrap());
        let left = Arc::downgrade(&weights);
        // No other owner remains, whether or not the thread has started to read.
        let ahead = ReadAhead::start(weights).unwrap();
        let stop = ahead.stop.clone();
        drop(ahead);
        assert!(
            stop.load(Ordering::Relaxed),
            "asked to stop, not only joined"
        );
        assert_eq!(Arc::strong_count(&stop), 1);
        assert!(left.upgrade().is_none());
        assert!(file.writable());
    }
}
