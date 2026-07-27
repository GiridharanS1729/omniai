use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

use keyring::Entry;
use tokio::sync::RwLock;
use zeroize::Zeroizing;

use crate::error::AppError;
use super::encryption::mask_secret;

const SERVICE_NAME: &str = "app.omniai.assistant";
const PROVIDER_KEY_PREFIX: &str = "provider.key.";
const CLIPBOARD_KEY_ID: &str = "clipboard.encryption.key";

/// Secure secret storage backed by the OS keychain.
/// On macOS: Keychain Services. On Windows: Credential Manager.
/// API keys are never returned to the frontend directly.
pub struct SecretService {
    provider_keys: RwLock<HashMap<String, Zeroizing<String>>>,
}

impl SecretService {
    pub fn new() -> Self {
        Self {
            provider_keys: RwLock::new(HashMap::new()),
        }
    }

    fn provider_key_id(provider_id: &str) -> String {
        format!("{PROVIDER_KEY_PREFIX}{provider_id}")
    }

    /// Store a provider API key securely.
    pub async fn set_provider_key(
        &self,
        provider_id: &str,
        secret: &str,
    ) -> Result<(), AppError> {
        self.set_secret(&Self::provider_key_id(provider_id), secret).await?;
        self.provider_keys
            .write()
            .await
            .insert(provider_id.to_string(), Zeroizing::new(secret.to_string()));
        Ok(())
    }

    /// Check if a provider key exists.
    pub async fn has_provider_key(&self, provider_id: &str) -> Result<bool, AppError> {
        if self.provider_keys.read().await.contains_key(provider_id) {
            return Ok(true);
        }
        self.has_secret(&Self::provider_key_id(provider_id)).await
    }

    /// Delete a provider API key.
    pub async fn delete_provider_key(&self, provider_id: &str) -> Result<(), AppError> {
        self.delete_secret(&Self::provider_key_id(provider_id)).await?;
        self.provider_keys.write().await.remove(provider_id);
        Ok(())
    }

    /// Get a masked representation safe for display. Never returns the full key.
    pub async fn masked_provider_key(
        &self,
        provider_id: &str,
    ) -> Result<Option<String>, AppError> {
        if let Some(secret) = self.provider_keys.read().await.get(provider_id) {
            return Ok(Some(mask_secret(secret)));
        }
        let key_id = Self::provider_key_id(provider_id);
        if !self.has_secret(&key_id).await? {
            return Ok(None);
        }
        let secret = self.get_secret_internal(&key_id).await?;
        self.provider_keys
            .write()
            .await
            .insert(provider_id.to_string(), Zeroizing::new(secret.clone()));
        Ok(Some(mask_secret(&secret)))
    }

    /// Execute a closure with the provider key. The key never leaves the closure.
    pub async fn with_provider_key<T, E, F, Fut>(
        &self,
        provider_id: &str,
        operation: F,
    ) -> Result<T, E>
    where
        F: FnOnce(Zeroizing<String>) -> Fut,
        Fut: Future<Output = Result<T, E>>,
        E: From<AppError>,
    {
        let cached_secret = {
            let provider_keys = self.provider_keys.read().await;
            provider_keys.get(provider_id).cloned()
        };
        let secret = if let Some(secret) = cached_secret {
            secret
        } else {
            let key_id = Self::provider_key_id(provider_id);
            let secret = Zeroizing::new(
                self.get_secret_internal(&key_id).await.map_err(E::from)?
            );
            self.provider_keys
                .write()
                .await
                .insert(provider_id.to_string(), secret.clone());
            secret
        };
        operation(secret).await
    }

    /// Get or generate the clipboard encryption key.
    pub async fn get_or_create_clipboard_key(&self) -> Result<String, AppError> {
        if self.has_secret(CLIPBOARD_KEY_ID).await? {
            return self.get_secret_internal(CLIPBOARD_KEY_ID).await;
        }
        let key = super::encryption::generate_key();
        let key_b64 = key.to_base64();
        self.set_secret(CLIPBOARD_KEY_ID, &key_b64).await?;
        Ok(key_b64)
    }

    // ---- Internal helpers (blocking keyring ops run in spawn_blocking) ----

    async fn set_secret(&self, id: &str, value: &str) -> Result<(), AppError> {
        let id = id.to_string();
        let value = value.to_string();
        tokio::task::spawn_blocking(move || {
            Entry::new(SERVICE_NAME, &id)
                .map_err(|e| AppError::Secret(format!("Keyring entry error: {e}")))?
                .set_password(&value)
                .map_err(|e| AppError::Secret(format!("Failed to store secret '{id}': {e}")))
        })
        .await
        .map_err(|e| AppError::Secret(format!("Task join error: {e}")))?
    }

    async fn has_secret(&self, id: &str) -> Result<bool, AppError> {
        let id = id.to_string();
        tokio::task::spawn_blocking(move || {
            match Entry::new(SERVICE_NAME, &id)
                .map_err(|e| AppError::Secret(format!("Keyring entry error: {e}")))?
                .get_password()
            {
                Ok(_) => Ok(true),
                Err(keyring::Error::NoEntry) => Ok(false),
                Err(e) => Err(AppError::Secret(format!("Keyring check error: {e}"))),
            }
        })
        .await
        .map_err(|e| AppError::Secret(format!("Task join error: {e}")))?
    }

    async fn get_secret_internal(&self, id: &str) -> Result<String, AppError> {
        let id = id.to_string();
        tokio::task::spawn_blocking(move || {
            Entry::new(SERVICE_NAME, &id)
                .map_err(|e| AppError::Secret(format!("Keyring entry error: {e}")))?
                .get_password()
                .map_err(|e| match e {
                    keyring::Error::NoEntry => AppError::Secret(format!("Secret '{id}' not found")),
                    other => AppError::Secret(format!("Failed to retrieve secret '{id}': {other}")),
                })
        })
        .await
        .map_err(|e| AppError::Secret(format!("Task join error: {e}")))?
    }

    async fn delete_secret(&self, id: &str) -> Result<(), AppError> {
        let id = id.to_string();
        tokio::task::spawn_blocking(move || {
            match Entry::new(SERVICE_NAME, &id)
                .map_err(|e| AppError::Secret(format!("Keyring entry error: {e}")))?
                .delete_password()
            {
                Ok(()) => Ok(()),
                Err(keyring::Error::NoEntry) => Ok(()), // Already gone
                Err(e) => Err(AppError::Secret(format!("Failed to delete secret '{id}': {e}"))),
            }
        })
        .await
        .map_err(|e| AppError::Secret(format!("Task join error: {e}")))?
    }
}

impl Default for SecretService {
    fn default() -> Self {
        Self::new()
    }
}

pub type SharedSecretService = Arc<SecretService>;
