use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use zeroize::Zeroizing;

use crate::error::AppError;

pub struct EncryptionKey(Zeroizing<[u8; 32]>);

impl EncryptionKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    pub fn from_base64(encoded: &str) -> Result<Self, AppError> {
        let bytes = BASE64
            .decode(encoded)
            .map_err(|e| AppError::Encryption(format!("Invalid key encoding: {e}")))?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| AppError::Encryption("Key must be 32 bytes".to_string()))?;
        Ok(Self::from_bytes(arr))
    }

    pub fn to_base64(&self) -> String {
        BASE64.encode(self.0.as_slice())
    }
}

/// Encrypt plaintext with AES-256-GCM. Returns (ciphertext_b64, nonce_b64).
pub fn encrypt(key: &EncryptionKey, plaintext: &str) -> Result<(String, String), AppError> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key.0.as_slice()));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);

    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_bytes())
        .map_err(|e| AppError::Encryption(format!("Encryption failed: {e}")))?;

    Ok((BASE64.encode(&ciphertext), BASE64.encode(nonce.as_slice())))
}

/// Decrypt AES-256-GCM ciphertext. Returns plaintext.
pub fn decrypt(
    key: &EncryptionKey,
    ciphertext_b64: &str,
    nonce_b64: &str,
) -> Result<Zeroizing<String>, AppError> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key.0.as_slice()));

    let ciphertext = BASE64
        .decode(ciphertext_b64)
        .map_err(|e| AppError::Encryption(format!("Invalid ciphertext encoding: {e}")))?;

    let nonce_bytes = BASE64
        .decode(nonce_b64)
        .map_err(|e| AppError::Encryption(format!("Invalid nonce encoding: {e}")))?;

    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext.as_slice())
        .map_err(|e| AppError::Encryption(format!("Decryption failed: {e}")))?;

    let text = String::from_utf8(plaintext)
        .map_err(|e| AppError::Encryption(format!("Invalid UTF-8 in decrypted content: {e}")))?;

    Ok(Zeroizing::new(text))
}

/// Generate a new random AES-256 encryption key
pub fn generate_key() -> EncryptionKey {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    EncryptionKey::from_bytes(bytes)
}

/// Mask a secret for display (show first 4 + last 4, mask middle)
pub fn mask_secret(secret: &str) -> String {
    let len = secret.len();
    if len <= 8 {
        return "•".repeat(len);
    }
    let prefix = &secret[..4];
    let suffix = &secret[len - 4..];
    format!("{}{}{}{}",
        prefix,
        "•".repeat(8),
        "••",
        suffix
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let key = generate_key();
        let plaintext = "Hello, OmniAI! This is a test secret.";

        let (ciphertext, nonce) = encrypt(&key, plaintext).unwrap();
        let decrypted = decrypt(&key, &ciphertext, &nonce).unwrap();

        assert_eq!(decrypted.as_str(), plaintext);
    }

    #[test]
    fn test_different_nonces_per_encrypt() {
        let key = generate_key();
        let plaintext = "test";

        let (_, nonce1) = encrypt(&key, plaintext).unwrap();
        let (_, nonce2) = encrypt(&key, plaintext).unwrap();

        // Nonces must be unique
        assert_ne!(nonce1, nonce2);
    }

    #[test]
    fn test_mask_secret() {
        let key = "AIzaSyTestKey123456789";
        let masked = mask_secret(key);
        assert!(masked.starts_with("AIza"), "should keep first 4");
        assert!(masked.ends_with(&key[key.len()-4..]), "should keep last 4");
        assert!(masked.contains('•'), "should have mask chars");
    }

    #[test]
    fn test_mask_short_secret() {
        assert_eq!(mask_secret("ab"), "••");
        assert_eq!(mask_secret("12345678"), "••••••••");
    }

    #[test]
    fn test_wrong_key_fails() {
        let key1 = generate_key();
        let key2 = generate_key();
        let plaintext = "secret data";

        let (ciphertext, nonce) = encrypt(&key1, plaintext).unwrap();
        let result = decrypt(&key2, &ciphertext, &nonce);

        assert!(result.is_err());
    }
}
