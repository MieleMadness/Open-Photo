//! Streaming SHA-256 for source identity. Keep the same lowercase digest on
//! every platform. Windows can hash large originals in the system provider.
use sha2::{Digest, Sha256};

pub(crate) enum SourceHash {
    Portable(Sha256),
    #[cfg(windows)]
    Windows(windows::Hash),
}

impl SourceHash {
    pub(crate) fn new(bytes: u64) -> Self {
        // Avoid a native allocation for small thumbnails and sidecars.
        #[cfg(windows)]
        if bytes >= 256 * 1024 {
            if let Some(hash) = windows::Hash::new() {
                return Self::Windows(hash);
            }
        }
        #[cfg(not(windows))]
        let _ = bytes;
        Self::Portable(Sha256::new())
    }

    pub(crate) fn update(&mut self, bytes: &[u8]) -> Result<(), String> {
        match self {
            Self::Portable(hash) => {
                hash.update(bytes);
                Ok(())
            }
            #[cfg(windows)]
            Self::Windows(hash) => hash.update(bytes),
        }
    }

    pub(crate) fn finish(self) -> Result<String, String> {
        let digest = match self {
            Self::Portable(hash) => hash.finalize(),
            #[cfg(windows)]
            Self::Windows(hash) => hash.finish()?.into(),
        };
        Ok(format!("{digest:x}"))
    }
}

#[cfg(windows)]
mod windows {
    use std::ptr;
    use windows_sys::Win32::Security::Cryptography::{
        BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCRYPT_HASH_HANDLE,
        BCRYPT_SHA256_ALG_HANDLE,
    };

    pub(crate) struct Hash(BCRYPT_HASH_HANDLE);

    impl Hash {
        pub(super) fn new() -> Option<Self> {
            let mut handle = ptr::null_mut();
            // SAFETY: the SHA-256 pseudo-handle needs no close. CNG allocates
            // the hash object and writes a handle owned by this wrapper.
            let status = unsafe {
                BCryptCreateHash(
                    BCRYPT_SHA256_ALG_HANDLE,
                    &mut handle,
                    ptr::null_mut(),
                    0,
                    ptr::null(),
                    0,
                    0,
                )
            };
            if status < 0 {
                return None;
            }
            Some(Self(handle))
        }

        pub(super) fn update(&mut self, bytes: &[u8]) -> Result<(), String> {
            let len = u32::try_from(bytes.len()).map_err(|_| "Source chunk too large")?;
            // SAFETY: this synchronous call reads exactly the borrowed slice.
            if unsafe { BCryptHashData(self.0, bytes.as_ptr(), len, 0) } < 0 {
                return Err("Could not hash the source file".into());
            }
            Ok(())
        }

        pub(super) fn finish(self) -> Result<[u8; 32], String> {
            let mut digest = [0; 32];
            // SAFETY: SHA-256 writes 32 bytes, then Drop releases the object.
            if unsafe { BCryptFinishHash(self.0, digest.as_mut_ptr(), 32, 0) } < 0 {
                return Err("Could not finish hashing the source file".into());
            }
            Ok(digest)
        }
    }

    impl Drop for Hash {
        fn drop(&mut self) {
            // SAFETY: the wrapper uniquely owns this successfully created hash.
            unsafe { BCryptDestroyHash(self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_source_digests_across_provider_and_chunk_boundaries() {
        let data: Vec<_> = (0..=255_u8).cycle().take(512 * 1024 + 31).collect();
        for len in [0, 1, 65_536, 262_143, 262_144, data.len()] {
            let mut hash = SourceHash::new(len as u64);
            #[cfg(windows)]
            assert_eq!(matches!(hash, SourceHash::Windows(_)), len >= 262_144);
            for chunk in data[..len].chunks(65_537) {
                hash.update(chunk).unwrap();
            }
            assert_eq!(
                hash.finish().unwrap(),
                format!("{:x}", Sha256::digest(&data[..len]))
            );
        }
    }
}
