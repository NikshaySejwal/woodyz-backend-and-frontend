use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use rand::RngCore;
use sha2::{Digest, Sha256};
use thiserror::Error;

const IV_LEN: usize = 12;
const MIN_KEY_BYTES: usize = 32;

/// Field-level AES-256-GCM cipher wire-compatible with Java's `EncryptedStringConverter`:
/// key = SHA-256(SUPPORT_ENCRYPTION_KEY), stored = Base64(12-byte IV || ciphertext || 16-byte tag).
#[derive(Clone)]
pub struct FieldCipher {
    cipher: Aes256Gcm,
}

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("encryption key must be at least {MIN_KEY_BYTES} bytes")]
    KeyTooShort,
    #[error("encryption failed")]
    EncryptFailed,
    #[error("decryption failed")]
    DecryptFailed,
}

impl FieldCipher {
    pub fn new(raw_key: &str) -> Result<Self, CryptoError> {
        if raw_key.trim().is_empty() || raw_key.len() < MIN_KEY_BYTES {
            return Err(CryptoError::KeyTooShort);
        }
        let digest = Sha256::digest(raw_key.as_bytes());
        let cipher = Aes256Gcm::new_from_slice(&digest).map_err(|_| CryptoError::KeyTooShort)?;
        Ok(Self { cipher })
    }

    pub fn encrypt(&self, plaintext: &str) -> Result<String, CryptoError> {
        let mut iv = [0u8; IV_LEN];
        rand::thread_rng().fill_bytes(&mut iv);
        let nonce = Nonce::from_slice(&iv);
        let ciphertext = self
            .cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|_| CryptoError::EncryptFailed)?;
        let mut combined = Vec::with_capacity(IV_LEN + ciphertext.len());
        combined.extend_from_slice(&iv);
        combined.extend_from_slice(&ciphertext);
        Ok(STANDARD.encode(combined))
    }

    pub fn decrypt(&self, encoded: &str) -> Result<String, CryptoError> {
        let combined = STANDARD
            .decode(encoded)
            .map_err(|_| CryptoError::DecryptFailed)?;
        if combined.len() <= IV_LEN {
            return Err(CryptoError::DecryptFailed);
        }
        let (iv, ciphertext) = combined.split_at(IV_LEN);
        let plaintext = self
            .cipher
            .decrypt(Nonce::from_slice(iv), ciphertext)
            .map_err(|_| CryptoError::DecryptFailed)?;
        String::from_utf8(plaintext).map_err(|_| CryptoError::DecryptFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_short_key() {
        assert!(matches!(
            FieldCipher::new("too-short"),
            Err(CryptoError::KeyTooShort)
        ));
    }

    #[test]
    fn roundtrip_and_random_iv() {
        let cipher = FieldCipher::new("0123456789abcdef0123456789abcdef").unwrap();
        let a = cipher.encrypt("hello support ticket").unwrap();
        let b = cipher.encrypt("hello support ticket").unwrap();
        assert_ne!(a, b);
        assert_eq!(cipher.decrypt(&a).unwrap(), "hello support ticket");
        assert_eq!(cipher.decrypt(&b).unwrap(), "hello support ticket");
    }

    #[test]
    fn rejects_tampered_ciphertext() {
        let cipher = FieldCipher::new("0123456789abcdef0123456789abcdef").unwrap();
        let mut raw = STANDARD.decode(cipher.encrypt("secret").unwrap()).unwrap();
        let last = raw.len() - 1;
        raw[last] ^= 0xff;
        assert!(matches!(
            cipher.decrypt(&STANDARD.encode(raw)),
            Err(CryptoError::DecryptFailed)
        ));
    }
}
