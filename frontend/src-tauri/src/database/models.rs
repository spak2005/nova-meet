use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct MeetingModel {
    pub id: String,
    pub title: String,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
    pub folder_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::Type)]
#[sqlx(transparent)]
pub struct DateTimeUtc(pub DateTime<Utc>);

impl From<NaiveDateTime> for DateTimeUtc {
    fn from(naive: NaiveDateTime) -> Self {
        DateTimeUtc(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc))
    }
}

// Renamed from TranscriptSegment to Transcript to match the table name
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Transcript {
    pub id: String,
    pub meeting_id: String,
    pub transcript: String,
    pub timestamp: String,
    pub summary: Option<String>,
    pub action_items: Option<String>,
    pub key_points: Option<String>,
    // Recording-relative timestamps for audio-transcript synchronization
    pub audio_start_time: Option<f64>,
    pub audio_end_time: Option<f64>,
    pub duration: Option<f64>,
}

/// Lifecycle of an AI-generated post-meeting follow-up draft.
///
/// Stored in the `status` column of `meeting_followups` as a lowercase string.
///
/// `Empty` is a terminal state distinct from `Error`: it means the pre-flight
/// transcript-quality check (see [`crate::transcript_quality`]) decided the
/// meeting had no meaningful speech, so we never called the LLM. The UI
/// surfaces this as a friendly "no speech captured" message rather than an
/// "it failed" error — no retry affordance is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FollowupStatus {
    Generating,
    Ready,
    Error,
    Sent,
    Empty,
}

impl FollowupStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            FollowupStatus::Generating => "generating",
            FollowupStatus::Ready => "ready",
            FollowupStatus::Error => "error",
            FollowupStatus::Sent => "sent",
            FollowupStatus::Empty => "empty",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "generating" => Some(FollowupStatus::Generating),
            "ready" => Some(FollowupStatus::Ready),
            "error" => Some(FollowupStatus::Error),
            "sent" => Some(FollowupStatus::Sent),
            "empty" => Some(FollowupStatus::Empty),
            _ => None,
        }
    }
}

/// Row representation of `meeting_followups`.
///
/// JSON-shaped fields (recipients, action items) are stored as TEXT so we keep
/// the schema simple. Higher layers (Tauri commands, frontend) deserialise them
/// into typed structures before exposing them.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct MeetingFollowup {
    pub id: String,
    pub meeting_id: String,
    pub status: String,
    pub subject: Option<String>,
    pub recipients_json: Option<String>,
    pub body_markdown: Option<String>,
    pub action_items_json: Option<String>,
    pub error_message: Option<String>,
    pub prompt_version: Option<String>,
    pub model: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub sent_at: Option<String>,
}

/// Lifecycle of a checkpoint generation job.
///
/// Stored in the `status` column of `meeting_checkpoint_jobs` as a lowercase
/// string. There is no `sent` state — checkpoints are internal-only.
///
/// `Empty` mirrors [`FollowupStatus::Empty`]: the pre-flight transcript
/// quality check rejected the transcript, so no LLM call was made. The
/// card renders a "nothing to pull out" message instead of an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckpointJobStatus {
    Generating,
    Ready,
    Error,
    Empty,
}

impl CheckpointJobStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            CheckpointJobStatus::Generating => "generating",
            CheckpointJobStatus::Ready => "ready",
            CheckpointJobStatus::Error => "error",
            CheckpointJobStatus::Empty => "empty",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "generating" => Some(CheckpointJobStatus::Generating),
            "ready" => Some(CheckpointJobStatus::Ready),
            "error" => Some(CheckpointJobStatus::Error),
            "empty" => Some(CheckpointJobStatus::Empty),
            _ => None,
        }
    }
}

/// Row representation of `meeting_checkpoint_jobs`.
///
/// One row per meeting, tracking generation status plus dismissal of the
/// top-right checkpoint card.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct MeetingCheckpointJob {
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

/// Row representation of `meeting_checkpoints`.
///
/// N rows per meeting, one per checkpoint item. `done` is stored as INTEGER
/// (0/1) per SQLite convention.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct MeetingCheckpoint {
    pub id: String,
    pub meeting_id: String,
    pub owner: Option<String>,
    pub task: String,
    pub due: Option<String>,
    pub done: i64,
    pub order_index: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct TranscriptSetting {
    pub id: String,
    pub provider: String,
    pub model: String,
    #[sqlx(rename = "whisperApiKey")]
    #[serde(rename = "whisperApiKey")]
    pub whisper_api_key: Option<String>,
    #[sqlx(rename = "deepgramApiKey")]
    #[serde(rename = "deepgramApiKey")]
    pub deepgram_api_key: Option<String>,
    #[sqlx(rename = "elevenLabsApiKey")]
    #[serde(rename = "elevenLabsApiKey")]
    pub eleven_labs_api_key: Option<String>,
    #[sqlx(rename = "groqApiKey")]
    #[serde(rename = "groqApiKey")]
    pub groq_api_key: Option<String>,
    #[sqlx(rename = "openaiApiKey")]
    #[serde(rename = "openaiApiKey")]
    pub openai_api_key: Option<String>,
}
