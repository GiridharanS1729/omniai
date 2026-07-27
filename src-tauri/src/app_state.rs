use std::collections::HashMap;
use std::sync::Arc;

use sqlx::SqlitePool;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::providers::ProviderRegistry;
use crate::security::SecretService;

pub type ActiveRequests = Arc<Mutex<HashMap<String, CancellationToken>>>;

/// Application-wide state shared across Tauri commands
pub struct AppState {
    pub db: SqlitePool,
    pub secrets: Arc<SecretService>,
    pub providers: Arc<ProviderRegistry>,
    pub active_requests: ActiveRequests,
}

impl AppState {
    pub fn new(db: SqlitePool, secrets: Arc<SecretService>, providers: Arc<ProviderRegistry>) -> Self {
        Self {
            db,
            secrets,
            providers,
            active_requests: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn register_request(&self, request_id: String) -> CancellationToken {
        let token = CancellationToken::new();
        self.active_requests.lock().await.insert(request_id, token.clone());
        token
    }

    pub async fn cancel_request(&self, request_id: &str) -> bool {
        if let Some(token) = self.active_requests.lock().await.remove(request_id) {
            token.cancel();
            true
        } else {
            false
        }
    }
}
