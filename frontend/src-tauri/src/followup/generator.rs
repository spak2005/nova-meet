//! Orchestrates a single follow-up generation: fetch transcript, stream the
//! proxy, persist the resulting draft.

use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter};

use super::client::{DraftFollowupRequest, FollowupEvent, ProxyLlmClient};
use super::config::{FOLLOWUP_MODEL, MAX_TRANSCRIPT_CHARS, PROMPT_VERSION};
use super::types::FollowupDoneEvent;
use crate::database::repositories::followup::FollowupRepository;

/// Tauri event names. Kept as constants so frontend services can mirror them
/// without typo risk. Listed centrally here for easy grep.
pub const EVT_GENERATING: &str = "followup-generating";
pub const EVT_PROGRESS: &str = "followup-progress";
pub const EVT_READY: &str = "followup-ready";
pub const EVT_ERROR: &str = "followup-error";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GeneratingPayload<'a> {
    meeting_id: &'a str,
    followup_id: &'a str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressPayload<'a> {
    meeting_id: &'a str,
    followup_id: &'a str,
    delta: &'a str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadyPayload<'a> {
    meeting_id: &'a str,
    followup_id: &'a str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorPayload<'a> {
    meeting_id: &'a str,
    followup_id: &'a str,
    message: &'a str,
}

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

    /// Emit `followup-generating`. Called by the Tauri command immediately
    /// after inserting the pending row, so the UI can open the dialog in
    /// the loading state before the proxy round-trip even starts.
    pub fn emit_generating(&self, meeting_id: &str, followup_id: &str) {
        let _ = self.app.emit(
            EVT_GENERATING,
            GeneratingPayload {
                meeting_id,
                followup_id,
            },
        );
    }

    fn emit_progress(&self, meeting_id: &str, followup_id: &str, delta: &str) {
        let _ = self.app.emit(
            EVT_PROGRESS,
            ProgressPayload {
                meeting_id,
                followup_id,
                delta,
            },
        );
    }

    fn emit_ready(&self, meeting_id: &str, followup_id: &str) {
        let _ = self.app.emit(
            EVT_READY,
            ReadyPayload {
                meeting_id,
                followup_id,
            },
        );
    }

    fn emit_error(&self, meeting_id: &str, followup_id: &str, message: &str) {
        let _ = self.app.emit(
            EVT_ERROR,
            ErrorPayload {
                meeting_id,
                followup_id,
                message,
            },
        );
    }

    /// Run a full generation cycle for one meeting.
    ///
    /// Assumes the caller has already inserted a row in `meeting_followups`
    /// with `status='generating'` (typically by `generate_followup` Tauri
    /// command in commands.rs). On success this row is flipped to `ready`
    /// with the parsed draft fields populated; on any failure it is flipped
    /// to `error` with the error message captured.
    ///
    /// Errors returned from this function are best-effort logging — by the
    /// time we return, the DB row already reflects success or failure, so
    /// the frontend's source of truth is the row, not the Result.
    pub async fn generate(&self, meeting_id: &str) -> Result<()> {
        let row = FollowupRepository::get_by_meeting_id(&self.pool, meeting_id)
            .await
            .context("loading meeting_followups row")?
            .ok_or_else(|| {
                anyhow!("no meeting_followups row found for meeting {meeting_id}; create_pending_followup must run first")
            })?;
        let followup_id = row.id;

        let outcome = self.run_generation(meeting_id, &followup_id).await;

        match &outcome {
            Ok(done) => {
                let recipients_json = serde_json::to_string(&done.draft.recipients)
                    .unwrap_or_else(|_| "[]".to_string());
                let action_items_json = serde_json::to_string(&done.draft.action_items)
                    .unwrap_or_else(|_| "[]".to_string());

                if let Err(e) = FollowupRepository::update_followup_ready(
                    &self.pool,
                    &followup_id,
                    &done.draft.subject,
                    &recipients_json,
                    &done.draft.body_markdown,
                    &action_items_json,
                    &done.prompt_version,
                    FOLLOWUP_MODEL,
                )
                .await
                {
                    log::error!("[followup] failed to persist ready row {followup_id}: {e:#}");
                }
                self.emit_ready(meeting_id, &followup_id);
            }
            Err(e) => {
                log::warn!("[followup] generation failed for {meeting_id}: {e:#}");
                let msg = format!("{e:#}");
                if let Err(persist_err) =
                    FollowupRepository::update_followup_error(&self.pool, &followup_id, &msg).await
                {
                    log::error!(
                        "[followup] failed to persist error row {followup_id}: {persist_err:#}"
                    );
                }
                self.emit_error(meeting_id, &followup_id, &msg);
            }
        }

        outcome.map(|_| ())
    }

    /// Inner helper that does the proxy round-trip and returns the parsed
    /// `done` event without touching the DB. Split out so `generate` can
    /// uniformly write ready/error rows from the result.
    async fn run_generation(
        &self,
        meeting_id: &str,
        followup_id: &str,
    ) -> Result<FollowupDoneEvent> {
        let (title, transcript) = self.load_meeting_for_proxy(meeting_id).await?;

        let req = DraftFollowupRequest {
            meeting_id: meeting_id.to_string(),
            title,
            transcript,
        };

        let mut stream = self
            .client
            .draft_followup_stream_with_retry(req)
            .await
            .context("opening proxy stream")?;

        let mut last_error: Option<String> = None;
        while let Some(raw) = stream.next().await {
            let raw = raw.context("reading proxy stream")?;
            match raw.into_followup_event()? {
                FollowupEvent::Token(tok) => {
                    self.emit_progress(meeting_id, followup_id, &tok.delta);
                }
                FollowupEvent::Done(done) => return Ok(done),
                FollowupEvent::Error(err) => {
                    last_error = Some(err.message);
                }
                FollowupEvent::Unknown { event, data } => {
                    log::debug!("[followup] ignoring unknown SSE event {event}: {data}");
                }
            }
        }

        Err(anyhow!(
            "proxy stream ended without a `done` event{}",
            last_error
                .map(|m| format!(": {m}"))
                .unwrap_or_default()
        ))
    }

    /// Pull the meeting title + a single concatenated transcript string. We
    /// query directly here (rather than going through MeetingsRepository) so
    /// we can stream transcripts in audio-time order without a Vec<Transcript>
    /// allocation that we don't need.
    async fn load_meeting_for_proxy(&self, meeting_id: &str) -> Result<(String, String)> {
        let title: (String,) = sqlx::query_as("SELECT title FROM meetings WHERE id = ?")
            .bind(meeting_id)
            .fetch_optional(&self.pool)
            .await
            .context("loading meeting title")?
            .ok_or_else(|| anyhow!("meeting {meeting_id} not found"))?;

        let rows: Vec<(String,)> = sqlx::query_as(
            r#"
            SELECT transcript FROM transcripts
             WHERE meeting_id = ?
             ORDER BY audio_start_time ASC
            "#,
        )
        .bind(meeting_id)
        .fetch_all(&self.pool)
        .await
        .context("loading transcripts")?;

        if rows.is_empty() {
            return Err(anyhow!(
                "meeting {meeting_id} has no transcripts to summarise"
            ));
        }

        let mut transcript = String::with_capacity(rows.len() * 64);
        for (chunk,) in rows {
            transcript.push_str(chunk.trim());
            transcript.push('\n');
        }

        if transcript.len() > MAX_TRANSCRIPT_CHARS {
            // Tail-bias the truncation: action items + decisions usually
            // happen toward the end of meetings, so we keep the end.
            let start = transcript.len() - MAX_TRANSCRIPT_CHARS;
            transcript = format!("[...transcript truncated...]\n{}", &transcript[start..]);
        }

        Ok((title.0, transcript))
    }
}

// PROMPT_VERSION is referenced indirectly via FollowupDoneEvent.prompt_version
// returned by the proxy; this assertion makes the link explicit so an editor
// renaming the constant catches the dependency.
const _: &str = PROMPT_VERSION;
