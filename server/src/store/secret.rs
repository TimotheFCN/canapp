//! Keeping passwords unreadable in the database file and its copies.
//!
//! The key is in a file of its own. Someone who has both files, or the whole
//! machine, can still read everything: the server itself must be able to.

use anyhow::{Context, Result, bail};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

const NONCE: usize = 24;

#[derive(Clone)]
pub struct Safe(XChaCha20Poly1305);

impl Safe {
    /// Uses the key in this file, which is made the first time.
    pub fn open(path: &Path) -> Result<Safe> {
        let made = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path);
        let key: [u8; 32] = match made {
            Ok(mut file) => {
                let key: [u8; 32] = rand::random();
                file.write_all(&key)?;
                file.sync_all()?;
                key
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let key = std::fs::read(path).with_context(|| path.display().to_string())?;
                key.try_into().ok().with_context(|| format!("{} is not a key", path.display()))?
            }
            Err(e) => return Err(e).with_context(|| path.display().to_string()),
        };
        Ok(Safe::with(key))
    }

    /// For what does not outlive the program.
    pub fn temporary() -> Safe {
        Safe::with(rand::random())
    }

    fn with(key: [u8; 32]) -> Safe {
        Safe(XChaCha20Poly1305::new(&Key::from(key)))
    }

    /// `place` says what this is. The result can only be read there, so that
    /// nobody can exchange two secrets in the file.
    pub fn seal(&self, place: &str, secret: &str) -> Result<Vec<u8>> {
        let nonce: [u8; NONCE] = rand::random();
        let sealed = self.0.encrypt(&XNonce::from(nonce), Payload { msg: secret.as_bytes(), aad: place.as_bytes() });
        let Ok(sealed) = sealed else { bail!("could not encrypt") };
        Ok([&nonce[..], &sealed].concat())
    }

    pub fn read(&self, place: &str, sealed: &[u8]) -> Result<String> {
        let (nonce, sealed) = sealed.split_first_chunk::<NONCE>().context("not something we encrypted")?;
        let payload = Payload { msg: sealed, aad: place.as_bytes() };
        match self.0.decrypt(&XNonce::from(*nonce), payload) {
            Ok(secret) => Ok(String::from_utf8(secret)?),
            Err(_) => bail!("this was encrypted with another key"),
        }
    }
}
