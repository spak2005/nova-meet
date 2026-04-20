//! Orchestrates a single checkpoint generation: fetch transcript, call the
//! proxy, persist the resulting items.
//!
//! Mirrors [`crate::followup::generator`]. Differences:
//!   - Items are many rows, not one, so `replace_checkpoints_for_meeting` is
//!     used instead of `update_followup_ready`.
//!   - No `sent` state — checkpoints are internal-only.

use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter};

use super::client::{CheckpointsRequest, ProxyCheckpointsClient};
use super::config::{CHECKPOINTS_MODEL, MAX_TRANSCRIPT_CHARS, PROMPT_VERSION};
use super::types::CheckpointsResponse;
use crate::database::repositories::checkpoints::{
    CheckpointInput, CheckpointRepository,
};
use crate::transcript_quality;

/// Three-way result of a generation attempt. `Empty` is distinct from
/// the anyhow::Error path so the caller can flip the job row to the
/// dedicated `empty` terminal state instead of a user-visible error.
enum GenerationOutcome {
    Items(CheckpointsResponse),
    Empty,
}

/// Tauri event names. Kept as constants so frontend services can mirror them
/// without typo risk.
pub const EVT_GENERATING: &str = "checkpoints-generating";
pub const EVT_READY: &str = "checkpoints-ready";
pub const EVT_ERROR: &str = "checkpoints-error";
/// Emitted when the pre-flight transcript-quality check rejected the
/// transcript, so no LLM call was made. Distinct from `EVT_ERROR` so the
/// checkpoint card can render a friendly "nothing to pull out" state
/// instead of a failure state.
pub const EVT_EMPTY: &str = "checkpoints-empty";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GeneratingPayload<'a> {
    meeting_id: &'a str,
    job_id: &'a str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadyPayload<'a> {
    meeting_id: &'a str,
    job_id: &'a str,
    count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorPayload<'a> {
    meeting_id: &'a str,
    job_id: &'a str,
    message: &'a str,
}

/// Payload for `checkpoints-empty`. Intentionally minimal — the frontend
/// just needs to know which job flipped to empty to update its UI; there
/// are no items or error message to carry.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EmptyPayload<'a> {
    meeting_id: &'a str,
    job_id: &'a str,
}

/// Per-meeting checkpoint generation orchestrator. Construct one per app
/// instance and reuse — the `ProxyCheckpointsClient` inside maintains a
/// connection pool.
pub struct CheckpointGenerator {
    pool: SqlitePool,
    client: ProxyCheckpointsClient,
    app: AppHandle,
}

impl CheckpointGenerator {
    pub fn new(pool: SqlitePool, app: AppHandle) -> Self {
        Self {
            pool,
            client: ProxyCheckpointsClient::new(),
            app,
        }
    }

    pub fn emit_generating(&self, meeting_id: &str, job_id: &str) {
        let _ = self.app.emit(
            EVT_GENERATING,
            GeneratingPayload {
                meeting_id,
                job_id,
            },
        );
    }

    fn emit_ready(&self, meeting_id: &str, job_id: &str, count: usize) {
        let _ = self.app.emit(
            EVT_READY,
            ReadyPayload {
                meeting_id,
                job_id,
                count,
            },
        );
    }

    fn emit_error(&self, meeting_id: &str, job_id: &str, message: &str) {
        let _ = self.app.emit(
            EVT_ERROR,
            ErrorPayload {
                meeting_id,
                job_id,
                message,
            },
        );
    }

    /// Emit `checkpoints-empty`. Called after the job row has been flipped
    /// to the `empty` terminal state by the pre-flight transcript-quality
    /// check.
    fn emit_empty(&self, meeting_id: &str, job_id: &str) {
        let _ = self.app.emit(
            EVT_EMPTY,
            EmptyPayload {
                meeting_id,
                job_id,
            },
        );
    }

    /// Run a full generation cycle for one meeting.
    ///
    /// Assumes the caller has already inserted a row in
    /// `meeting_checkpoint_jobs` with `status='generating'` (typically by
    /// `generate_checkpoints` in commands.rs). On success the child items
    /// are replaced and the job row flips to `ready`; on any failure the
    /// job row flips to `error` with the message captured.
    pub async fn generate(&self, meeting_id: &str) -> Result<()> {
        let job = CheckpointRepository::get_job_by_meeting(&self.pool, meeting_id)
            .await
            .context("loading meeting_checkpoint_jobs row")?
            .ok_or_else(|| {
                anyhow!("no meeting_checkpoint_jobs row found for meeting {meeting_id}; create_pending_job must run first")
            })?;
        let job_id = job.id;

        let outcome = self.run_generation(meeting_id).await;

        match &outcome {
            Ok(GenerationOutcome::Items(resp)) => {
                let items: Vec<CheckpointInput> = resp
                    .items
                    .iter()
                    .map(|it| CheckpointInput {
                        owner: it.owner.clone(),
                        task: it.task.clone(),
                        due: it.due.clone(),
                    })
                    .collect();

                let count = items.len();

                if let Err(e) = CheckpointRepository::replace_checkpoints_for_meeting(
                    &self.pool,
                    meeting_id,
                    &items,
                )
                .await
                {
                    log::error!(
                        "[checkpoints] failed to persist items for {meeting_id}: {e:#}"
                    );
                }

                if let Err(e) = CheckpointRepository::update_job_ready(
                    &self.pool,
                    &job_id,
                    &resp.prompt_version,
                    CHECKPOINTS_MODEL,
                )
                .await
                {
                    log::error!(
                        "[checkpoints] failed to flip job {job_id} to ready: {e:#}"
                    );
                }

                self.emit_ready(meeting_id, &job_id, count);
            }
            Ok(GenerationOutcome::Empty) => {
                // Pre-flight rejected the transcript. Flip the job row to
                // the dedicated `empty` terminal state and emit
                // `checkpoints-empty` so the card renders a friendly
                // "nothing to pull out" body (not an error body).
                //
                // Any stale item rows from a prior generation for this
                // meeting are deleted so the empty state doesn't render
                // with leftover checklist items.
                if let Err(e) = CheckpointRepository::replace_checkpoints_for_meeting(
                    &self.pool,
                    meeting_id,
                    &[],
                )
                .await
                {
                    log::error!(
                        "[checkpoints] failed to clear items for {meeting_id} on empty outcome: {e:#}"
                    );
                }

                if let Err(e) = CheckpointRepository::update_job_empty(&self.pool, &job_id).await
                {
                    log::error!(
                        "[checkpoints] failed to flip job {job_id} to empty: {e:#}"
                    );
                }

                self.emit_empty(meeting_id, &job_id);
            }
            Err(e) => {
                log::warn!("[checkpoints] generation failed for {meeting_id}: {e:#}");
                let msg = format!("{e:#}");
                if let Err(persist_err) =
                    CheckpointRepository::update_job_error(&self.pool, &job_id, &msg).await
                {
                    log::error!(
                        "[checkpoints] failed to persist error row {job_id}: {persist_err:#}"
                    );
                }
                self.emit_error(meeting_id, &job_id, &msg);
            }
        }

        outcome.map(|_| ())
    }

    /// Inner helper that does the proxy round-trip and returns the parsed
    /// response without touching the DB.
    ///
    /// Pre-flight: if the concatenated transcript doesn't clear
    /// `transcript_quality::is_meaningful` (silent recording, Whisper
    /// hallucinations, etc.) we short-circuit with
    /// `GenerationOutcome::Empty` and never call the proxy.
    async fn run_generation(&self, meeting_id: &str) -> Result<GenerationOutcome> {
        let (title, transcript) = self.load_meeting_for_proxy(meeting_id).await?;

        if !transcript_quality::is_meaningful(&transcript) {
            log::info!(
                "[checkpoints] skipping proxy call for {meeting_id}: transcript failed quality check ({} chars)",
                transcript.chars().count()
            );
            return Ok(GenerationOutcome::Empty);
        }

        let req = CheckpointsRequest {
            meeting_id: meeting_id.to_string(),
            title,
            transcript,
        };

        self.client
            .generate_with_retry(req)
            .await
            .map(GenerationOutcome::Items)
            .context("calling proxy")
    }

    /// Pull the meeting title + a single concatenated transcript string.
    ///
    /// Same tail-bias truncation rule as the follow-up generator: action
    /// items typically happen toward the end of a meeting, so if we have to
    /// truncate we keep the tail.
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
                "meeting {meeting_id} has no transcripts to extract checkpoints from"
            ));
        }

        let mut transcript = String::with_capacity(rows.len() * 64);
        for (chunk,) in rows {
            transcript.push_str(chunk.trim());
            transcript.push('\n');
        }

        if transcript.len() > MAX_TRANSCRIPT_CHARS {
            let start = transcript.len() - MAX_TRANSCRIPT_CHARS;
            transcript = format!("[...transcript truncated...]\n{}", &transcript[start..]);
        }

        Ok((title.0, transcript))
    }
}

// PROMPT_VERSION is referenced indirectly via CheckpointsResponse.prompt_version
// returned by the proxy; this assertion makes the link explicit so an editor
// renaming the constant catches the dependency.
const _: &str = PROMPT_VERSION;
