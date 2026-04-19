//! Orchestrates a single follow-up generation: fetch transcript, stream the
//! proxy, persist the resulting draft.

use sqlx::SqlitePool;
use tauri::AppHandle;

use super::client::ProxyLlmClient;

/// Per-meeting follow-up generation orchestrator. Construct one per app
/// instance and reuse — the `ProxyLlmClient` inside maintains a connection
/// pool and is cheap to clone.
pub struct FollowupGenerator {
    pool: SqlitePool,
    client: ProxyLlmClient,
    app: AppHandle,
}

impl FollowupGenerator {
    pub fn new(pool: SqlitePool, app: AppHandle) -> Self {
        Self {
            pool,
            client: ProxyLlmClient::new(),
            app,
        }
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub fn client(&self) -> &ProxyLlmClient {
        &self.client
    }

    pub fn app(&self) -> &AppHandle {
        &self.app
    }
}
