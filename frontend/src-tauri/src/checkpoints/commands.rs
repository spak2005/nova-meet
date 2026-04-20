//! Tauri command handlers exposed to the frontend for the checkpoints
//! feature.
//!
//! Pattern mirrors [`crate::followup::commands`]:
//!   - `generate_checkpoints` kicks off generation and fires-and-forgets
//!     the proxy round-trip on a spawned task
//!   - `list_checkpoints` + `get_checkpoint_job` hydrate the UI
//!   - `toggle_checkpoint_done` / `dismiss_checkpoints` are user actions

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use super::generator::{CheckpointGenerator, EVT_GENERATING};
use super::types::{CheckpointJobView, CheckpointView};
use crate::database::models::{MeetingCheckpoint, MeetingCheckpointJob};
use crate::database::repositories::checkpoints::CheckpointRepository;
use crate::state::AppState;

fn job_row_to_view(row: MeetingCheckpointJob) -> CheckpointJobView {
    CheckpointJobView {
        id: row.id,
        meeting_id: row.meeting_id,
        status: row.status,
        error_message: row.error_message,
        prompt_version: row.prompt_version,
        model: row.model,
        dismissed_at: row.dismissed_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn item_row_to_view(row: MeetingCheckpoint) -> CheckpointView {
    CheckpointView {
        id: row.id,
        meeting_id: row.meeting_id,
        owner: row.owner,
        task: row.task,
        due: row.due,
        done: row.done != 0,
        order_index: row.order_index,
        created_at: row.created_at,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GeneratingPayload {
    meeting_id: String,
    job_id: String,
}

/// Kick off checkpoint extraction for `meeting_id`. Returns the freshly-
/// created job id. The proxy round-trip happens on a spawned task; the
/// frontend listens for `checkpoints-ready` / `checkpoints-error` events.
///
/// If a job already exists for this meeting it is replaced
/// (see [`CheckpointRepository::create_pending_job`]).
#[tauri::command]
pub async fn generate_checkpoints(
    app: AppHandle,
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<String, String> {
    let pool = state.db_manager.pool().clone();

    let job_id = CheckpointRepository::create_pending_job(&pool, &meeting_id)
        .await
        .map_err(|e| format!("failed to create pending checkpoint job: {e}"))?;

    // Emit synchronously so the card can render in the generating state
    // before the proxy round-trip starts.
    let _ = app.emit(
        EVT_GENERATING,
        GeneratingPayload {
            meeting_id: meeting_id.clone(),
            job_id: job_id.clone(),
        },
    );

    // Fire-and-forget: errors are persisted to the job row + emitted as
    // checkpoints-error events by the generator itself.
    let app_clone = app.clone();
    let meeting_id_clone = meeting_id.clone();
    tokio::spawn(async move {
        let generator = CheckpointGenerator::new(pool, app_clone);
        if let Err(e) = generator.generate(&meeting_id_clone).await {
            log::warn!(
                "[checkpoints] generate task ended with error for {meeting_id_clone}: {e:#}"
            );
        }
    });

    Ok(job_id)
}

/// Return the job row for a meeting, or `None` if generation was never
/// started. Used by the frontend to rehydrate state when reopening a past
/// meeting.
#[tauri::command]
pub async fn get_checkpoint_job(
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<Option<CheckpointJobView>, String> {
    let pool = state.db_manager.pool();

    let row = CheckpointRepository::get_job_by_meeting(pool, &meeting_id)
        .await
        .map_err(|e| format!("failed to load checkpoint job: {e}"))?;

    Ok(row.map(job_row_to_view))
}

/// List the checkpoint items for a meeting in the order the model emitted
/// them. Returns an empty list if none exist.
#[tauri::command]
pub async fn list_checkpoints(
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<Vec<CheckpointView>, String> {
    let pool = state.db_manager.pool();

    let rows = CheckpointRepository::list_by_meeting(pool, &meeting_id)
        .await
        .map_err(|e| format!("failed to list checkpoints: {e}"))?;

    Ok(rows.into_iter().map(item_row_to_view).collect())
}

/// Flip a single checkpoint's done flag. Idempotent.
#[tauri::command]
pub async fn toggle_checkpoint_done(
    state: State<'_, AppState>,
    checkpoint_id: String,
    done: bool,
) -> Result<bool, String> {
    let pool = state.db_manager.pool();

    CheckpointRepository::set_done(pool, &checkpoint_id, done)
        .await
        .map_err(|e| format!("failed to toggle checkpoint: {e}"))
}

/// Stamp `dismissed_at` on the job row so the card won't re-appear.
/// Idempotent.
#[tauri::command]
pub async fn dismiss_checkpoints(
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<bool, String> {
    let pool = state.db_manager.pool();

    CheckpointRepository::mark_dismissed(pool, &meeting_id)
        .await
        .map_err(|e| format!("failed to dismiss checkpoints: {e}"))
}
