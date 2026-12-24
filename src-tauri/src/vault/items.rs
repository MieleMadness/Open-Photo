//! Per-item work: saving a decrypted copy, permanent removal and damage reports.
use super::*;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use windows_sys::Win32::{
    Foundation::{GENERIC_READ, GENERIC_WRITE},
    Storage::FileSystem::{
        FileDispositionInfo, SetFileInformationByHandle, DELETE, FILE_DISPOSITION_INFO,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
    },
};
const CANCELLED: &str = "Saving the copy was cancelled or the vault locked. No copy was saved.";

#[derive(Serialize)]
pub(super) struct DamagedItem {
    pub id: String,
    /// True when the encrypted file is gone, false when it cannot be verified.
    pub missing: bool,
}
/// Report whether one stored object is missing or damaged. A file that is only busy, and a
/// cancelled check, are errors rather than damage.
pub(super) fn damage(
    store: &Storage,
    vault: &str,
    object: &Object,
    cancel: &impl Fn() -> bool,
) -> Result<Option<DamagedItem>, String> {
    let path = store.object_path(&object.id)?;
    let report = |missing| {
        Ok(Some(DamagedItem {
            id: object.id.clone(),
            missing,
        }))
    };
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return report(true),
        Err(e) => return Err(io_error(e)),
        Ok(metadata) if !metadata.is_file() => return report(false),
        Ok(_) => {}
    }
    let probe = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&path)
        .map_err(|_| "A vault file is in use. Close other programs and retry.")?;
    drop(probe);
    let result =
        regular(&path, false).and_then(|mut file| verify_object(&mut file, vault, object, cancel));
    if cancel() {
        return Err("Vault verification cancelled or locked".into());
    }
    if result.is_ok() {
        Ok(None)
    } else {
        report(false)
    }
}
pub(super) fn damaged_items(
    store: &Storage,
    vault: &str,
    catalog: &Catalog,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<DamagedItem>, String> {
    let mut found = Vec::new();
    for object in &catalog.items {
        found.extend(damage(store, vault, object, cancel)?);
    }
    Ok(found)
}

/// Accept names Windows keeps exactly as written. The canonical destination uses a verbatim
/// path, where Windows would not normalize or refuse the others.
pub(super) fn ordinary_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix)
                .is_some_and(|n| n.chars().count() == 1 && !n.starts_with('0'))
        });
    !name.is_empty()
        && !device
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
}

/// Decrypted bytes that are not published yet. While the file is being written and checked,
/// Windows deletes it when its only handle closes, including when the process ends abruptly.
struct PlaintextStage {
    path: PathBuf,
    file: Option<File>,
}
impl PlaintextStage {
    fn create(parent: &Path) -> Result<Self, String> {
        let path = parent.join(format!(".openphoto-copy-{}.tmp", crypto::id()?));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
            .share_mode(0)
            .open(&path)
            .map_err(|_| "A file could not be created in that folder. Choose another folder.")?;
        let stage = Self {
            path,
            file: Some(file),
        };
        // Some network folders do not support this. Drop and discard still remove the file.
        let _ = stage.delete_on_close(true);
        Ok(stage)
    }
    fn delete_on_close(&self, delete: bool) -> std::io::Result<()> {
        let Some(file) = self.file.as_ref() else {
            return Ok(());
        };
        let info = FILE_DISPOSITION_INFO { DeleteFile: delete };
        // SAFETY: the handle is open with DELETE access and info is live for the call.
        let result = unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle() as _,
                FileDispositionInfo,
                (&info as *const FILE_DISPOSITION_INFO).cast(),
                std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        };
        if result == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
    fn fill(
        &mut self,
        source: &mut File,
        vault: &str,
        object: &Object,
        cancel: &impl Fn() -> bool,
    ) -> Result<(), String> {
        let file = self.file.as_mut().ok_or(CANCELLED)?;
        decrypt_object(
            source,
            vault,
            object,
            &mut |plain| {
                file.write_all(plain).map_err(io_error)?;
                #[cfg(test)]
                tests::crash::point("export-partial-write");
                Ok(())
            },
            cancel,
        )?;
        file.sync_all().map_err(io_error)?;
        // Read back what was written, through the same exclusive handle.
        file.seek(SeekFrom::Start(0)).map_err(io_error)?;
        let mut hash = Sha256::new();
        let mut bytes = 0;
        let mut buffer = Zeroizing::new(vec![0; CHUNK as usize]);
        loop {
            if cancel() {
                return Err(CANCELLED.into());
            }
            let count = file.read(&mut buffer).map_err(io_error)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
            bytes += count as u64;
        }
        if bytes != object.bytes || format!("{:x}", hash.finalize()) != object.digest {
            return Err("The saved copy failed verification and was removed.".into());
        }
        Ok(())
    }
    fn publish(&mut self, destination: &Path, cancel: &impl Fn() -> bool) -> Result<(), String> {
        if cancel() {
            return Err(CANCELLED.into());
        }
        // If this cannot be cleared, closing removes the file and publication fails safely.
        let _ = self.delete_on_close(false);
        self.file.take();
        #[cfg(test)]
        tests::crash::point("export-before-commit");
        atomic_until(cancel, || {
            crate::safe_output::publish(&self.path, destination)
        })
        .map_err(|error| match (error.kind(), error.raw_os_error()) {
            (std::io::ErrorKind::Interrupted, _) => CANCELLED.to_string(),
            (_, Some(80 | 183)) => {
                "That file already exists and was not replaced. Choose a new name.".into()
            }
            _ => io_error(error),
        })?;
        #[cfg(test)]
        tests::crash::point("export-after-commit");
        Ok(())
    }
    /// Remove an unpublished file and say so if Windows keeps it.
    fn discard(mut self, error: String) -> String {
        self.file.take();
        match remove_retrying(&self.path) {
            Ok(()) => error,
            Err(_) => format!(
                "{error} An unfinished decrypted file could not be removed. Delete {} yourself.",
                self.path.display()
            ),
        }
    }
}
impl Drop for PlaintextStage {
    fn drop(&mut self) {
        self.file.take();
        let _ = fs::remove_file(&self.path);
    }
}

impl VaultState {
    /// Save one decrypted, verified copy outside the vault without replacing any file.
    pub(super) fn export(&self, token: &str, id: &str, destination: &Path) -> Result<(), String> {
        let _operation = self.operation.lock().map_err(poisoned)?;
        let lease = self.lease(token, true)?;
        let store = self.store()?;
        let name = destination
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| ordinary_name(n))
            .ok_or("Choose an ordinary Windows filename")?;
        let parent = destination
            .parent()
            .and_then(|p| fs::canonicalize(p).ok())
            .ok_or("Choose an existing folder")?;
        if parent.starts_with(fs::canonicalize(&store.path).map_err(io_error)?)
            || excluded_path(&parent)
        {
            return Err("Save the copy outside the vault directory".into());
        }
        let destination = parent.join(name);
        if fs::symlink_metadata(&destination).is_ok() {
            return Err("That file already exists and was not replaced. Choose a new name.".into());
        }
        let (header, _) = store.state()?;
        let catalog = catalog(&header, &lease.master)?;
        let object = catalog
            .items
            .iter()
            .find(|o| o.id == id)
            .ok_or("Vault item is unavailable")?;
        if crate::video_export::available_space(&parent)?
            .is_some_and(|free| free < object.bytes + 8 * 1024 * 1024)
        {
            return Err("Not enough space to save this copy".into());
        }
        let cancelled = || !self.current(&lease, true);
        // Authenticate everything before any plaintext reaches the disk. The handle stops
        // other writers, and the second pass authenticates again.
        let mut source = regular(&store.object_path(id)?, false)?;
        verify_object(&mut source, &header.id, object, &cancelled)?;
        let mut stage = PlaintextStage::create(&parent)?;
        let result = stage
            .fill(&mut source, &header.id, object, &cancelled)
            .and_then(|()| stage.publish(&destination, &cancelled));
        result.map_err(|error| stage.discard(error))
    }

    /// Permanently remove one item. The new catalog is committed before its object is deleted.
    pub(super) fn remove(&self, token: &str, id: &str) -> Result<Vec<Item>, String> {
        let _operation = self.operation.lock().map_err(poisoned)?;
        let lease = self.lease(token, true)?;
        let store = self.store()?;
        let (mut header, old) = store.state()?;
        let mut catalog = catalog(&header, &lease.master)?;
        let index = catalog
            .items
            .iter()
            .position(|o| o.id == id)
            .ok_or("Vault item is unavailable")?;
        self.finish_removals(&store, &header.id, &lease.master, &catalog);
        let earlier = store.removals(&header.id, &lease.master);
        let mut pending = earlier.clone();
        pending.push(id.to_string());
        if !self.current(&lease, true) {
            return Err("Vault removal cancelled or locked. Nothing was removed.".into());
        }
        store.set_removals(&header.id, &lease.master, &pending)?;
        #[cfg(test)]
        tests::crash::point("remove-before-publish");
        drop(catalog.items.remove(index));
        let published = set_catalog(&mut header, &lease.master, &catalog)
            .and_then(|()| store.publish(&old, &header, || !self.current(&lease, true)));
        if let Err(error) = published {
            let _ = store.set_removals(&header.id, &lease.master, &earlier);
            return Err(error);
        }
        #[cfg(test)]
        tests::crash::point("remove-catalog-published");
        self.finish_removals(&store, &header.id, &lease.master, &catalog);
        if !self.current(&lease, false) {
            return Err("The item was removed, then the vault locked.".into());
        }
        Ok(summaries(&catalog))
    }

    /// Finish confirmed removals. Only objects named in the vault's own sealed record and
    /// absent from the current catalog are deleted. Failures stay recorded for a later unlock.
    pub(super) fn finish_removals(
        &self,
        store: &Storage,
        vault: &str,
        master: &[u8],
        catalog: &Catalog,
    ) {
        let recorded = store.removals(vault, master);
        if recorded.is_empty() {
            return;
        }
        let remaining: Vec<String> = recorded
            .iter()
            .filter(|id| !catalog.items.iter().any(|o| &o.id == *id))
            .filter(|id| store.delete_object(id).is_err())
            .cloned()
            .collect();
        #[cfg(test)]
        tests::crash::point("remove-object-deleted");
        if remaining != recorded {
            let _ = store.set_removals(vault, master, &remaining);
        }
    }
}
