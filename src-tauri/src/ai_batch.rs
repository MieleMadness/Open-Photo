//! Cancellation for manual semantic, OCR and People batches.
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tokio::sync::OwnedMutexGuard;

const RESERVATION_LIFETIME: Duration = Duration::from_secs(30);
const MAX_TRACKED_BATCHES: usize = 32;
const UNAVAILABLE: &str = "Manual AI batch tracking is unavailable";
const CANCELLED: &str = "Manual AI batch cancelled, expired or already started";

struct Entry {
    created: Instant,
    claimed: bool,
    cancelled: Arc<AtomicBool>,
}

#[derive(Clone, Default)]
struct Jobs(Arc<Mutex<HashMap<String, Entry>>>);

impl Jobs {
    fn begin(&self) -> Result<String, String> {
        let mut jobs = self.0.lock().map_err(|_| UNAVAILABLE)?;
        jobs.retain(|_, job| job.claimed || job.created.elapsed() < RESERVATION_LIFETIME);
        if jobs.len() >= MAX_TRACKED_BATCHES {
            return Err("Too many manual AI batches are pending".into());
        }
        let id = crate::video_project::id();
        jobs.insert(
            id.clone(),
            Entry {
                created: Instant::now(),
                claimed: false,
                cancelled: Arc::new(AtomicBool::new(false)),
            },
        );
        Ok(id)
    }

    fn claim(&self, id: &str) -> Result<Lease, String> {
        let mut jobs = self.0.lock().map_err(|_| UNAVAILABLE)?;
        let job = jobs.get_mut(id).ok_or(CANCELLED)?;
        if job.claimed {
            return Err(CANCELLED.into());
        }
        if job.created.elapsed() >= RESERVATION_LIFETIME {
            jobs.remove(id);
            return Err(CANCELLED.into());
        }
        job.claimed = true;
        Ok(Lease {
            id: id.into(),
            jobs: self.clone(),
            cancelled: job.cancelled.clone(),
        })
    }

    fn cancel(&self, id: &str) -> Result<bool, String> {
        let mut jobs = self.0.lock().map_err(|_| UNAVAILABLE)?;
        let Some(job) = jobs.get(id) else {
            return Ok(false);
        };
        if job.claimed {
            job.cancelled.store(true, Ordering::SeqCst);
        } else {
            jobs.remove(id);
        }
        Ok(true)
    }
}

struct Lease {
    id: String,
    jobs: Jobs,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Ok(mut jobs) = self.jobs.0.lock() {
            jobs.remove(&self.id);
        }
    }
}

fn global() -> &'static Jobs {
    static JOBS: OnceLock<Jobs> = OnceLock::new();
    JOBS.get_or_init(Jobs::default)
}

#[tauri::command]
pub fn start_manual_ai_batch() -> Result<String, String> {
    global().begin()
}

#[tauri::command]
pub fn cancel_manual_ai_batch(job_id: String) -> Result<bool, String> {
    global().cancel(&job_id)
}

/// The blocking worker owns the lease until its sessions and admission guards drop.
pub(crate) struct Batch(Option<Lease>);

impl Batch {
    pub(crate) fn claim(job_id: Option<&str>) -> Result<Self, String> {
        Ok(Self(job_id.map(|id| global().claim(id)).transpose()?))
    }

    fn cancelled(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|lease| lease.cancelled.load(Ordering::SeqCst))
    }

    /// Retain the first guard through model destruction. Release startup before
    /// admitting the first image.
    pub(crate) fn start(&self) -> Option<(OwnedMutexGuard<()>, OwnedMutexGuard<()>)> {
        let residency = crate::ai_work_gate::retained(|| self.cancelled())?;
        let startup = self.unit()?;
        Some((residency, startup))
    }

    pub(crate) fn unit(&self) -> Option<OwnedMutexGuard<()>> {
        crate::ai_work_gate::batch_unit(|| self.cancelled())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_ids_are_single_use_and_cancel_before_claim_is_final() {
        let jobs = Jobs::default();
        let abandoned = jobs.begin().unwrap();
        assert!(jobs.cancel(&abandoned).unwrap());
        assert!(jobs.claim(&abandoned).is_err());

        let live = jobs.begin().unwrap();
        let lease = jobs.claim(&live).unwrap();
        assert!(jobs.claim(&live).is_err());
        assert!(!jobs.cancel(&abandoned).unwrap());
        assert!(!lease.cancelled.load(Ordering::SeqCst));
        assert!(jobs.cancel(&live).unwrap());
        assert!(lease.cancelled.load(Ordering::SeqCst));
        assert!(jobs.0.lock().unwrap().contains_key(&live));
        drop(lease);
        assert!(!jobs.cancel(&live).unwrap());
    }

    #[test]
    fn reservations_expire_and_cancelled_workers_count_until_they_exit() {
        let jobs = Jobs::default();
        let expired = jobs.begin().unwrap();
        jobs.0.lock().unwrap().get_mut(&expired).unwrap().created =
            Instant::now() - RESERVATION_LIFETIME;
        assert!(jobs.claim(&expired).is_err());
        let leases: Vec<_> = (0..MAX_TRACKED_BATCHES)
            .map(|_| {
                let id = jobs.begin().unwrap();
                let lease = jobs.claim(&id).unwrap();
                jobs.cancel(&id).unwrap();
                lease
            })
            .collect();
        assert!(jobs.begin().is_err());
        drop(leases);
        assert!(jobs.begin().is_ok());
    }

    #[test]
    fn cancelled_batch_cannot_start_or_admit_an_image() {
        let id = start_manual_ai_batch().unwrap();
        let batch = Batch::claim(Some(&id)).unwrap();
        assert!(cancel_manual_ai_batch(id.clone()).unwrap());
        assert!(batch.start().is_none());
        assert!(batch.unit().is_none());
        drop(batch);
        assert!(!cancel_manual_ai_batch(id).unwrap());
    }
}
