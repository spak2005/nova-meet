//! Wire-shape mirrors of the `/v1/checkpoints` proxy contract, plus the
//! shapes the Tauri commands return to the frontend.
//!
//! Field names match the backend JSON Schema 1:1 — keep them in sync.

use serde::{Deserialize, Serialize};

/// One checkpoint item as returned by the proxy. `owner` and `due` are
/// nullable: the model only populates them when explicitly stated in the
/// transcript.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointItem {
    pub owner: Option<String>,
    pub task: String,
    pub due: Option<String>,
}

/// Top-level response body from `POST /v1/checkpoints`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointsResponse {
    pub meeting_id: String,
    pub prompt_version: String,
    pub items: Vec<CheckpointItem>,
}

/// Shape returned by the `get_checkpoint_job` Tauri command. Hydrated from
/// the `meeting_checkpoint_jobs` row; field names are camelCase for the
/// frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointJobView {
    pub id: String,
    pub meeting_id: String,
    pub status: String,
    pub error_message: Option<String>,
    pub prompt_version: Option<String>,
    pub model: Option<String>,
    pub dismissed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Shape returned by the `list_checkpoints` Tauri command for each item.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointView {
    pub id: String,
    pub meeting_id: String,
    pub owner: Option<String>,
    pub task: String,
    pub due: Option<String>,
    pub done: bool,
    pub order_index: i64,
    pub created_at: String,
}
