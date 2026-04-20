//! Orchestrates a single follow-up generation: fetch transcript, call the
//! proxy, persist the resulting draft.

use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter};

use super::client::{DraftFollowupRequest, ProxyLlmClient};
use super::config::{FOLLOWUP_MODEL, MAX_TRANSCRIPT_CHARS, PROMPT_VERSION};
use super::types::FollowupDoneEvent;
use crate::database::repositories::followup::FollowupRepository;
use crate::transcript_quality;

/// Three-way result of a generation attempt. `Empty` is distinct from
/// `Err` so the caller can flip the row to the dedicated `empty` terminal
/// state instead of a user-visible error.
enum GenerationOutcome {
    Draft(FollowupDoneEvent),
    Empty,
}

/// Tauri event names. Kept as constants so frontend services can mirror them
/// without typo risk. Listed centrally here for easy grep.
pub const EVT_GENERATING: &str = "followup-generating";
pub const EVT_READY: &str = "followup-ready";
pub const EVT_ERROR: &str = "followup-error";
/// Emitted when the pre-flight transcript-quality check rejected the
/// transcript, so no LLM call was made. Distinct from `EVT_ERROR` so the
/// frontend can render a friendly "no speech captured" state instead of
/// a failure state.
pub const EVT_EMPTY: &str = "followup-empty";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GeneratingPayload<'a> {
    meeting_id: &'a str,
    followup_id: &'a str,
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

/// Payload for `followup-empty`. Intentionally minimal — the frontend just
/// needs to know "which draft flipped to empty" to update its UI; there's
/// no error message or draft body to carry.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EmptyPayload<'a> {
    meeting_id: &'a str,
    followup_id: &'a str,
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

    /// Emit `followup-empty`. Called after the DB row has been flipped to
    /// the `empty` terminal state by the pre-flight transcript-quality
    /// check.
    fn emit_empty(&self, meeting_id: &str, followup_id: &str) {
        let _ = self.app.emit(
            EVT_EMPTY,
            EmptyPayload {
                meeting_id,
                followup_id,
            },
        );
    }

    /// Run a full generation cycle for one meeting.
    ///
    /// `followup_id` is the id returned by `create_pending_followup` for
    /// *this* generation attempt. It is threaded in explicitly rather than
    /// re-derived from `meeting_id` so two overlapping generate calls for
    /// the same meeting don't clobber each other: if the user re-triggers
    /// generation while Task A is in flight, `create_pending_followup`
    /// produces a new row B; Task A still writes to its own id A, and the
    /// UPDATE WHERE id = ? on the replaced row is a silent no-op.
    ///
    /// On success this row is flipped to `ready` with the parsed draft
    /// fields populated; on any failure it is flipped to `error` with the
    /// error message captured.
    ///
    /// Errors returned from this function are best-effort logging — by the
    /// time we return, the DB row already reflects success or failure, so
    /// the frontend's source of truth is the row, not the Result.
    pub async fn generate(&self, meeting_id: &str, followup_id: &str) -> Result<()> {
        let outcome = self.run_generation(meeting_id, followup_id).await;

        match &outcome {
            Ok(GenerationOutcome::Draft(done)) => {
                let recipients_json = serde_json::to_string(&done.draft.recipients)
                    .unwrap_or_else(|_| "[]".to_string());
                let action_items_json = serde_json::to_string(&done.draft.action_items)
                    .unwrap_or_else(|_| "[]".to_string());

                // update_followup_ready returns Ok(false) when the row we
                // were working on has already been replaced (a newer
                // generation run took over). Don't emit a `ready` event in
                // that case — the frontend is tracking the newer followup
                // id and a stale event would either be filtered out or, if
                // the ids happened to collide in a listener, overwrite
                // fresher state.
                match FollowupRepository::update_followup_ready(
                    &self.pool,
                    followup_id,
                    &done.draft.subject,
                    &recipients_json,
                    &done.draft.body_markdown,
                    &action_items_json,
                    &done.prompt_version,
                    FOLLOWUP_MODEL,
                )
                .await
                {
                    Ok(true) => self.emit_ready(meeting_id, followup_id),
                    Ok(false) => log::info!(
                        "[followup] ready result for {followup_id} dropped: row replaced by newer run"
                    ),
                    Err(e) => log::error!(
                        "[followup] failed to persist ready row {followup_id}: {e:#}"
                    ),
                }
            }
            Ok(GenerationOutcome::Empty) => {
                // Pre-flight rejected the transcript. Flip the row to the
                // dedicated `empty` terminal state and emit the distinct
                // `followup-empty` event so the UI can render a friendly
                // "no speech captured" body (no retry affordance).
                //
                // Same row-replaced guard as the ready/error paths: don't
                // emit a stale event for a row that's already been replaced
                // by a newer run.
                match FollowupRepository::update_followup_empty(&self.pool, followup_id).await {
                    Ok(true) => self.emit_empty(meeting_id, followup_id),
                    Ok(false) => log::info!(
                        "[followup] empty result for {followup_id} dropped: row replaced by newer run"
                    ),
                    Err(e) => log::error!(
                        "[followup] failed to persist empty row {followup_id}: {e:#}"
                    ),
                }
            }
            Err(e) => {
                log::warn!("[followup] generation failed for {meeting_id}: {e:#}");
                let msg = format!("{e:#}");
                // Same guard as the ready path: a stale error event for a
                // replaced row would pollute the newer run's UI.
                match FollowupRepository::update_followup_error(&self.pool, followup_id, &msg)
                    .await
                {
                    Ok(true) => self.emit_error(meeting_id, followup_id, &msg),
                    Ok(false) => log::info!(
                        "[followup] error result for {followup_id} dropped: row replaced by newer run"
                    ),
                    Err(persist_err) => log::error!(
                        "[followup] failed to persist error row {followup_id}: {persist_err:#}"
                    ),
                }
            }
        }

        outcome.map(|_| ())
    }

    /// Inner helper that does the proxy round-trip and returns the parsed
    /// response without touching the DB. Split out so `generate` can
    /// uniformly write ready / empty / error rows from the result.
    ///
    /// Pre-flight: if the concatenated transcript doesn't clear the
    /// `transcript_quality::is_meaningful` heuristic (silent recording,
    /// Whisper hallucinations, etc.) we short-circuit with
    /// `GenerationOutcome::Empty` and never call the proxy. This is the
    /// point of the whole feature — see commit history around commit 1.
    async fn run_generation(
        &self,
        meeting_id: &str,
        _followup_id: &str,
    ) -> Result<GenerationOutcome> {
        let (title, transcript) = self.load_meeting_for_proxy(meeting_id).await?;

        if !transcript_quality::is_meaningful(&transcript) {
            log::info!(
                "[followup] skipping proxy call for {meeting_id}: transcript failed quality check ({} chars)",
                transcript.chars().count()
            );
            return Ok(GenerationOutcome::Empty);
        }

        let req = DraftFollowupRequest {
            meeting_id: meeting_id.to_string(),
            title,
            transcript,
        };

        self.client
            .draft_followup_with_retry(req)
            .await
            .map(GenerationOutcome::Draft)
            .context("calling proxy")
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
            //
            // Slicing a String by byte index panics if the index lands inside a
            // multi-byte UTF-8 character (e.g. names like "José", accented place
            // names, emoji). Walk backwards to the nearest char boundary before
            // slicing so arbitrary transcript content is safe to truncate.
            let mut start = transcript.len() - MAX_TRANSCRIPT_CHARS;
            while !transcript.is_char_boundary(start) {
                start -= 1;
            }
            transcript = format!("[...transcript truncated...]\n{}", &transcript[start..]);
        }

        Ok((title.0, transcript))
    }
}

// PROMPT_VERSION is referenced indirectly via FollowupDoneEvent.prompt_version
// returned by the proxy; this assertion makes the link explicit so an editor
// renaming the constant catches the dependency.
const _: &str = PROMPT_VERSION;
