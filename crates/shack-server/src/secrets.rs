//! Encryption of stored secrets (passwords, API keys) with a key kept on this computer.
//!
//! The data model document, Section 3.3, asks for credentials to be "encrypted at rest in the
//! database, keyed to a locally-stored machine key". The key is 32 random bytes in a file next
//! to the database (`machine.key`), created on first use; secrets are sealed with
//! ChaCha20-Poly1305 under a fresh random nonce each time.
//!
//! What this protects against: a copy of the database on its own (a backup, a file shared to
//! get help, a synced folder) reveals no secrets. What it doesn't: anyone who can read both
//! files, which includes anything running as the same user. Keep the key file out of shared
//! folders, and don't copy it along with the database unless the credentials should go too;
//! without it the stored secrets just need entering again.

use std::io::Write;
use std::path::Path;

use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};

const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;

/// The key secrets are sealed with.
#[derive(Clone)]
pub struct MachineKey {
    cipher: ChaCha20Poly1305,
}

impl MachineKey {
    /// Reads the key from `path`, creating it (readable only by the current user, where the
    /// platform allows) if it doesn't exist.
    pub fn load_or_create(path: &Path) -> Result<Self, String> {
        match std::fs::read(path) {
            Ok(bytes) if bytes.len() == KEY_LEN => Ok(Self::from_bytes(Key::from_slice(&bytes))),
            Ok(_) => Err(format!(
                "{} is not a valid key file (it should be {KEY_LEN} bytes); move it aside to \
                 create a new one (stored passwords will then need entering again)",
                path.display()
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let key = ChaCha20Poly1305::generate_key(&mut OsRng);
                write_private(path, &key)
                    .map_err(|e| format!("could not create {}: {e}", path.display()))?;
                Ok(Self::from_bytes(&key))
            }
            Err(e) => Err(format!("could not read {}: {e}", path.display())),
        }
    }

    /// A key that lives only in memory, for tests.
    pub fn ephemeral() -> Self {
        Self::from_bytes(&ChaCha20Poly1305::generate_key(&mut OsRng))
    }

    fn from_bytes(key: &Key) -> Self {
        Self {
            cipher: ChaCha20Poly1305::new(key),
        }
    }

    /// Seals `plain`: a random nonce followed by the ciphertext and its tag.
    pub fn seal(&self, plain: &[u8]) -> Vec<u8> {
        let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
        let mut out = nonce.to_vec();
        out.extend(
            self.cipher
                .encrypt(&nonce, plain)
                .expect("encrypting in memory cannot fail"),
        );
        out
    }

    /// Opens what [`seal`](Self::seal) produced. Fails if the data was sealed with another key
    /// or has been altered.
    pub fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        if sealed.len() < NONCE_LEN {
            return Err("stored secret is damaged".into());
        }
        let (nonce, ciphertext) = sealed.split_at(NONCE_LEN);
        self.cipher
            .decrypt(Nonce::from_slice(nonce), ciphertext)
            .map_err(|_| {
                "stored secret can't be read with this computer's key (was the database \
                 copied from another computer?); enter it again"
                    .into()
            })
    }
}

#[cfg(unix)]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// On Windows a new file in the per-user data folder (`%APPDATA%`) inherits that folder's
/// permissions, which already limit it to the user.
#[cfg(not(unix))]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_secrets_open_with_the_same_key_only() {
        let key = MachineKey::ephemeral();
        let sealed = key.seal(b"hunter2");
        assert_ne!(&sealed[NONCE_LEN..], b"hunter2");
        assert_eq!(key.open(&sealed).unwrap(), b"hunter2");
        // A fresh nonce each time: the same secret never looks the same twice.
        assert_ne!(key.seal(b"hunter2"), sealed);
        assert!(MachineKey::ephemeral().open(&sealed).is_err());
        let mut tampered = sealed.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(key.open(&tampered).is_err());
        assert!(key.open(b"short").is_err());
    }

    #[test]
    fn the_key_file_is_created_once_and_reused() {
        let dir = std::env::temp_dir().join(format!("shack-key-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("machine.key");
        let _ = std::fs::remove_file(&path);
        let first = MachineKey::load_or_create(&path).unwrap();
        let sealed = first.seal(b"secret");
        let again = MachineKey::load_or_create(&path).unwrap();
        assert_eq!(again.open(&sealed).unwrap(), b"secret");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::write(&path, b"too short").unwrap();
        assert!(MachineKey::load_or_create(&path).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
