//! Guided recovery of a damaged main vault list from its second copy.
use super::*;
/// What the second copy holds, shown before anything is changed.
#[derive(Serialize)]
pub(super) struct Recovery {
    pub items: usize,
    /// Listed items whose encrypted file is gone or has the wrong length.
    pub missing: usize,
    /// Encrypted files that the recovered list does not mention.
    pub unlisted: usize,
    /// The main list itself was still readable; only its key section came from the copy.
    pub complete: bool,
}
struct Source {
    raw: Vec<u8>,
    header: Header,
    master: Zeroizing<Vec<u8>>,
    catalog: Catalog,
    complete: bool,
}
impl VaultState {
    /// Open the second copy with the PIN and Windows account, after confirming that the main
    /// state really is damaged. The caller holds the operation lock.
    fn recovery_source(&self, store: &Storage, pin: &str) -> Result<Source, String> {
        if pin.is_empty() || pin.len() > 256 {
            return Err("Enter your vault PIN or passphrase".into());
        }
        let state = match store.health()? {
            Health::Ready(header, _) if self.damaged.load(Ordering::SeqCst) => Some(header),
            Health::Ready(..) => {
                return Err("The main vault list is readable. Unlock the vault instead.".into())
            }
            Health::Damaged => None,
        };
        let (copy, raw) = store
            .state_copy()
            .ok_or("The second copy is missing or damaged too. Restore an encrypted backup.")?;
        let master = self.verify_pin(&copy, pin)?;
        self.success()?;
        if let Some(state) = state {
            if open_catalog(&state, &master).is_ok() {
                if unwrap(&state, pin).is_ok() {
                    self.damaged.store(false, Ordering::SeqCst);
                    return Err("The main vault list is readable. Unlock the vault instead.".into());
                }
                // Keep the newest list and take only the key section from the copy.
                let header = Header {
                    catalog: state.catalog.clone(),
                    ..copy
                };
                return Ok(Source {
                    raw: serde_json::to_vec(&header).map_err(io_error)?,
                    catalog: catalog(&header, &master)?,
                    header,
                    master,
                    complete: true,
                });
            }
        }
        Ok(Source {
            raw,
            catalog: catalog(&copy, &master)?,
            header: copy,
            master,
            complete: false,
        })
    }
    pub(super) fn inspect_recovery_at(&self, pin: &str, epoch: u64) -> Result<Recovery, String> {
        let _operation = self.operation.lock().map_err(poisoned)?;
        let workspace = (self.authority)()?;
        self.admission(epoch, &workspace)?;
        let store = self.store()?;
        let source = self.recovery_source(&store, pin)?;
        let mut missing = 0;
        for object in &source.catalog.items {
            let path = store.object_path(&object.id)?;
            if !fs::symlink_metadata(&path)
                .is_ok_and(|m| m.is_file() && m.len() == cipher_len(object))
            {
                missing += 1;
            }
        }
        let recovery = Recovery {
            items: source.catalog.items.len(),
            missing,
            unlisted: store.unlisted(&source.catalog)?,
            complete: source.complete,
        };
        self.admission(epoch, &workspace)?;
        Ok(recovery)
    }
    pub(super) fn recover_at(&self, pin: &str, epoch: u64) -> Result<Grant, String> {
        let _operation = self.operation.lock().map_err(poisoned)?;
        let workspace = (self.authority)()?;
        self.admission(epoch, &workspace)?;
        let store = self.store()?;
        let source = self.recovery_source(&store, pin)?;
        self.admission(epoch, &workspace)?;
        if source.complete {
            // The copy must hold the newest list before the damaged file is renamed.
            store.sync_copy(&source.raw)?;
        }
        // The recovered list may be older than a recorded removal, so leave those files alone.
        store.set_removals(&source.header.id, &source.master, &[])?;
        store.recover_state(&source.raw, || self.admission(epoch, &workspace).is_err())?;
        #[cfg(test)]
        tests::crash::point("recover-after-publish");
        self.damaged.store(false, Ordering::SeqCst);
        self.grant(source.master, &source.catalog, workspace, epoch)
    }
}
