//! Process-local worker endpoints for advisory cleanup; not an execution lock.
use std::sync::{Arc, Mutex};
#[derive(Default)]
struct State {
    epoch: u64,
    active: usize,
    invalid: bool,
}
#[derive(Clone, Default)]
pub(crate) struct Work(Arc<Mutex<State>>);
pub(crate) struct Worker(Work);
impl Work {
    #[cfg(test)]
    pub(crate) fn unavailable_fixture() -> Self {
        let work = Self::default();
        work.0.lock().unwrap().invalid = true;
        work
    }
    pub(crate) fn begin(&self) -> Result<Worker, String> {
        let mut state = self
            .0
            .lock()
            .map_err(|_| "Render worker observation is unavailable")?;
        if state.invalid {
            return Err("Render worker observation requires restart".into());
        }
        let epoch = state
            .epoch
            .checked_add(1)
            .ok_or("Render work epoch exhausted")?;
        let active = state
            .active
            .checked_add(1)
            .ok_or("Render worker count exhausted")?;
        state.epoch = epoch;
        state.active = active;
        Ok(Worker(self.clone()))
    }
    pub(crate) fn idle_stamp(&self) -> Result<u64, String> {
        let state = self
            .0
            .lock()
            .map_err(|_| "Render worker observation is unavailable")?;
        if state.invalid || state.active != 0 {
            return Err(
                "Preview/export work is pending; wait for workers to exit before cleanup review"
                    .into(),
            );
        }
        Ok(state.epoch)
    }
    pub(crate) fn recheck(&self, stamp: u64) -> Result<(), String> {
        if self.idle_stamp()? != stamp {
            return Err("Preview/export work changed during cleanup review; check again".into());
        }
        Ok(())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Ok(mut state) = self.0 .0.lock() {
            match (state.active.checked_sub(1), state.epoch.checked_add(1)) {
                (Some(active), Some(epoch)) => {
                    state.active = active;
                    state.epoch = epoch;
                }
                _ => state.invalid = true,
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_and_completed_workers_cannot_match_an_earlier_idle_endpoint() {
        let work = Work::default();
        let before = work.idle_stamp().unwrap();
        let worker = work.begin().unwrap();
        assert!(work.idle_stamp().is_err());
        assert!(work.recheck(before).is_err());
        drop(worker);
        assert!(work.recheck(before).is_err());
        let fresh = work.idle_stamp().unwrap();
        work.recheck(fresh).unwrap();
    }
    #[test]
    fn queued_and_replacement_workers_are_independent_of_registry_or_status_lifetimes() {
        let work = Work::default();
        let old = work.begin().unwrap();
        let next = work.begin().unwrap();
        drop(next);
        assert!(work.idle_stamp().is_err());
        drop(old);
        assert!(work.idle_stamp().is_ok());
    }
    #[test]
    fn blocking_worker_owns_observation_until_thread_completion() {
        let work = Work::default();
        let worker = work.begin().unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let _worker = worker;
            receive.recv().unwrap();
        });
        assert!(work.idle_stamp().is_err());
        send.send(()).unwrap();
        thread.join().unwrap();
        assert!(work.idle_stamp().is_ok());
    }
    #[test]
    fn job_destruction_precedes_worker_release_including_unwind() {
        struct Job(Work);
        impl Drop for Job {
            fn drop(&mut self) {
                assert!(self.0.idle_stamp().is_err());
            }
        }
        for panic in [false, true] {
            let work = Work::default();
            let _ = std::panic::catch_unwind(|| {
                let _owned = (Job(work.clone()), work.begin().unwrap());
                if panic {
                    panic!("fixture");
                }
            });
            assert!(work.idle_stamp().is_ok());
        }
    }
    #[test]
    fn panic_and_failed_admission_release_their_worker_tokens() {
        let work = Work::default();
        let before = work.idle_stamp().unwrap();
        assert!(std::panic::catch_unwind(|| {
            let _worker = work.begin().unwrap();
            panic!("fixture");
        })
        .is_err());
        assert!(work.idle_stamp().is_ok());
        assert!(work.recheck(before).is_err());
    }
    #[test]
    fn clones_share_endpoints_but_other_process_state_is_not_inferred() {
        let work = Work::default();
        let clone = work.clone();
        let worker = clone.begin().unwrap();
        assert!(work.idle_stamp().is_err());
        assert!(Work::default().idle_stamp().is_ok());
        drop(worker);
        clone.recheck(work.idle_stamp().unwrap()).unwrap();
    }
    #[test]
    fn epoch_exhaustion_never_wraps_into_a_valid_old_stamp() {
        let work = Work::default();
        work.0.lock().unwrap().epoch = u64::MAX;
        assert!(work.begin().is_err());
        work.0.lock().unwrap().epoch = u64::MAX - 1;
        let worker = work.begin().unwrap();
        drop(worker);
        assert!(work.idle_stamp().is_err());
    }
}
