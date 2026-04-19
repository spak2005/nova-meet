//! Wire-shape mirrors of the proxy contract, plus the shapes the Tauri
//! commands return to the frontend.

use serde::{Deserialize, Serialize};

/// One participant the model identified from the transcript. `email` is
/// always `None` in v0 — the user fills addresses in themselves.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowupRecipient {
    pub name: String,
    pub email: Option<String>,
}

/// One action item explicitly committed in the meeting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowupActionItem {
    pub owner: Option<String>,
    pub task: String,
    pub due: Option<String>,
}

/// The `draft` payload nested inside the proxy's `done` SSE event.
/// Field names match the backend JSON Schema 1:1 — keep them in sync.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowupDraft {
    pub subject: String,
    pub recipients: Vec<FollowupRecipient>,
    pub body_markdown: String,
    pub action_items: Vec<FollowupActionItem>,
}

/// Top-level `done` SSE event payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowupDoneEvent {
    pub meeting_id: String,
    pub prompt_version: String,
    pub draft: FollowupDraft,
}

/// `token` SSE event payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowupTokenEvent {
    pub delta: String,
}

/// `error` SSE event payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowupErrorEvent {
    pub message: String,
}

/// Shape returned by the `get_followup` Tauri command. Hydrated from the
/// `meeting_followups` row by parsing the JSON columns.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowupView {
    pub id: String,
    pub meeting_id: String,
    pub status: String,
    pub subject: Option<String>,
    pub recipients: Vec<FollowupRecipient>,
    pub body_markdown: Option<String>,
    pub action_items: Vec<FollowupActionItem>,
    pub error_message: Option<String>,
    pub prompt_version: Option<String>,
    pub model: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub sent_at: Option<String>,
}
