//! One read-only cleanup worker at a time, including cancelled workers still unwinding.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, Weak,
};
use std::time::{Duration, Instant};

const RESERVATION_LIFETIME: Duration = Duration::from_secs(30);
const CANCELLED: &str = "Cleanup review cancelled or expired";
struct Job {
    id: String,
    created: Instant,
    claimed: AtomicBool,
    cancelled: AtomicBool,
}
#[derive(Default)]
struct Inner {
    slot: Mutex<Option<Arc<Job>>>,
}
#[derive(Default)]
pub struct ReviewJobs {
    inner: Arc<Inner>,
}
pub(crate) struct Lease {
    job: Arc<Job>,
    owner: Weak<Inner>,
}
impl Lease {
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.job.cancelled.load(Ordering::SeqCst) {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(owner) = self.owner.upgrade() {
            if let Ok(mut slot) = owner.slot.lock() {
                if slot.as_ref().is_some_and(|job| Arc::ptr_eq(job, &self.job)) {
                    *slot = None;
                }
            }
        }
    }
}
impl ReviewJobs {
    fn begin(&self) -> Result<String, String> {
        let mut slot = self
            .inner
            .slot
            .lock()
            .map_err(|_| "Cleanup review worker unavailable")?;
        if let Some(job) = slot.as_ref() {
            if job.claimed.load(Ordering::SeqCst) || job.created.elapsed() < RESERVATION_LIFETIME {
                return Err(
                    "Another cleanup review is finishing. Close it and retry in a moment".into(),
                );
            }
            job.cancelled.store(true, Ordering::SeqCst);
        }
        let id = crate::video_project::id();
        *slot = Some(Arc::new(Job {
            id: id.clone(),
            created: Instant::now(),
            claimed: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
        }));
        Ok(id)
    }
    pub(crate) fn claim(&self, id: &str) -> Result<Lease, String> {
        let mut slot = self
            .inner
            .slot
            .lock()
            .map_err(|_| "Cleanup review worker unavailable")?;
        let job = slot
            .as_ref()
            .filter(|job| job.id == id)
            .ok_or(CANCELLED)?
            .clone();
        if job.claimed.load(Ordering::SeqCst) || job.cancelled.load(Ordering::SeqCst) {
            return Err(CANCELLED.into());
        }
        if job.created.elapsed() >= RESERVATION_LIFETIME {
            job.cancelled.store(true, Ordering::SeqCst);
            *slot = None;
            return Err(CANCELLED.into());
        }
        job.claimed.store(true, Ordering::SeqCst);
        Ok(Lease {
            job,
            owner: Arc::downgrade(&self.inner),
        })
    }
    fn cancel(&self, id: &str) {
        if let Ok(mut slot) = self.inner.slot.lock() {
            if let Some(job) = slot.as_ref().filter(|job| job.id == id) {
                job.cancelled.store(true, Ordering::SeqCst);
                // An active worker retains the slot until its lease drops. Cancellation
                // must never admit another worker while an OS read is still in flight.
                if !job.claimed.load(Ordering::SeqCst) {
                    *slot = None;
                }
            }
        }
    }
    pub(crate) fn cancel_all(&self) {
        if let Ok(mut slot) = self.inner.slot.lock() {
            if let Some(job) = slot.as_ref() {
                job.cancelled.store(true, Ordering::SeqCst);
                if !job.claimed.load(Ordering::SeqCst) {
                    *slot = None;
                }
            }
        }
    }
}
#[tauri::command]
pub fn start_library_recycle_review(jobs: tauri::State<'_, ReviewJobs>) -> Result<String, String> {
    jobs.begin()
}
#[tauri::command]
pub fn cancel_library_recycle_review(jobs: tauri::State<'_, ReviewJobs>, job_id: String) {
    jobs.cancel(&job_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn racing_starts_admit_only_one_reservation() {
        let jobs = ReviewJobs::default();
        let barrier = std::sync::Barrier::new(8);
        let ids = std::thread::scope(|scope| {
            let pending = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        jobs.begin()
                    })
                })
                .collect::<Vec<_>>();
            pending
                .into_iter()
                .filter_map(|job| job.join().unwrap().ok())
                .collect::<Vec<_>>()
        });
        assert_eq!(ids.len(), 1);
        jobs.cancel(&ids[0]);
        assert!(jobs.begin().is_ok());
    }
    #[test]
    fn reservations_are_bounded_and_cancellation_before_claim_releases_them() {
        let jobs = ReviewJobs::default();
        let id = jobs.begin().unwrap();
        assert!(jobs.begin().is_err());
        jobs.cancel(&id);
        assert!(jobs.claim(&id).is_err());
        assert!(jobs.begin().is_ok());
    }
    #[test]
    fn cancelled_active_worker_holds_slot_until_it_has_finished() {
        let jobs = ReviewJobs::default();
        let id = jobs.begin().unwrap();
        let lease = jobs.claim(&id).unwrap();
        jobs.cancel(&id);
        assert!(lease.check().is_err());
        assert!(jobs.begin().is_err());
        assert!(jobs.claim(&id).is_err());
        drop(lease);
        assert!(jobs.begin().is_ok());
    }
    #[test]
    fn claim_is_single_use_and_unknown_cancellation_cannot_affect_owner() {
        let jobs = ReviewJobs::default();
        let id = jobs.begin().unwrap();
        assert!(jobs.claim("unknown").is_err());
        let lease = jobs.claim(&id).unwrap();
        assert!(jobs.claim(&id).is_err());
        jobs.cancel("unknown");
        assert!(lease.check().is_ok());
        drop(lease);
        let next = jobs.begin().unwrap();
        jobs.cancel(&id);
        assert!(jobs.claim(&next).is_ok());
    }
    #[test]
    fn abandoned_reservations_expire_but_active_workers_do_not() {
        let jobs = ReviewJobs::default();
        let old = jobs.begin().unwrap();
        {
            let mut slot = jobs.inner.slot.lock().unwrap();
            Arc::get_mut(slot.as_mut().unwrap()).unwrap().created =
                Instant::now() - RESERVATION_LIFETIME;
        }
        assert!(jobs.claim(&old).is_err());
        let id = jobs.begin().unwrap();
        let lease = jobs.claim(&id).unwrap();
        assert!(lease.check().is_ok());
        assert!(jobs.begin().is_err());
    }
    #[test]
    fn stale_reservation_is_replaced_without_unbounded_pending_jobs() {
        let jobs = ReviewJobs::default();
        let old = jobs.begin().unwrap();
        {
            let mut slot = jobs.inner.slot.lock().unwrap();
            Arc::get_mut(slot.as_mut().unwrap()).unwrap().created =
                Instant::now() - RESERVATION_LIFETIME;
        }
        let new = jobs.begin().unwrap();
        jobs.cancel(&old);
        assert!(jobs.claim(&old).is_err());
        assert!(jobs.claim(&new).is_ok());
    }
    #[test]
    fn window_cleanup_cancels_reserved_and_active_jobs() {
        let jobs = ReviewJobs::default();
        let reserved = jobs.begin().unwrap();
        jobs.cancel_all();
        assert!(jobs.claim(&reserved).is_err());
        let id = jobs.begin().unwrap();
        let lease = jobs.claim(&id).unwrap();
        jobs.cancel_all();
        assert!(lease.check().is_err());
        assert!(jobs.begin().is_err());
        drop(lease);
        assert!(jobs.begin().is_ok());
    }
    #[test]
    fn unwinding_worker_releases_slot() {
        let jobs = ReviewJobs::default();
        let id = jobs.begin().unwrap();
        let lease = jobs.claim(&id).unwrap();
        assert!(std::panic::catch_unwind(move || {
            let _lease = lease;
            panic!("synthetic worker failure");
        })
        .is_err());
        assert!(jobs.begin().is_ok());
    }
}
