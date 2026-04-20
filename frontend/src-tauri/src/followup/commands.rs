//! Tauri command handlers exposed to the frontend.

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use super::generator::{FollowupGenerator, EVT_GENERATING};
use super::types::{FollowupActionItem, FollowupRecipient, FollowupView};
use crate::database::models::MeetingFollowup;
use crate::database::repositories::followup::FollowupRepository;
use crate::state::AppState;

/// Convert a raw DB row to the camelCase shape the frontend consumes,
/// parsing the JSON-encoded columns into typed Rust structures.
///
/// JSON parse errors are tolerated: an unparseable column degrades to an
/// empty list rather than failing the whole command, since the user can
/// still see + edit the rest of the draft.
fn row_to_view(row: MeetingFollowup) -> FollowupView {
    let recipients: Vec<FollowupRecipient> = row
        .recipients_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    let action_items: Vec<FollowupActionItem> = row
        .action_items_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    FollowupView {
        id: row.id,
        meeting_id: row.meeting_id,
        status: row.status,
        subject: row.subject,
        recipients,
        body_markdown: row.body_markdown,
        action_items,
        error_message: row.error_message,
        prompt_version: row.prompt_version,
        model: row.model,
        created_at: row.created_at,
        updated_at: row.updated_at,
        sent_at: row.sent_at,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GeneratingPayload {
    meeting_id: String,
    followup_id: String,
}

/// Kick off generation of a follow-up email for `meeting_id`.
///
/// Returns the freshly-created `meeting_followups.id` immediately. The
/// actual proxy round-trip happens on a spawned task; the frontend should
/// listen for `followup-ready` / `followup-error` events on the same
/// `meetingId` to react to completion.
///
/// If a follow-up already exists for this meeting it is replaced
/// (see `FollowupRepository::create_pending_followup`).
#[tauri::command]
pub async fn generate_followup(
    app: AppHandle,
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<String, String> {
    let pool = state.db_manager.pool().clone();

    let followup_id = FollowupRepository::create_pending_followup(&pool, &meeting_id)
        .await
        .map_err(|e| format!("failed to create pending followup: {e}"))?;

    // Emit synchronously so the dialog can open immediately in the
    // generating state, before the proxy round-trip starts.
    let _ = app.emit(
        EVT_GENERATING,
        GeneratingPayload {
            meeting_id: meeting_id.clone(),
            followup_id: followup_id.clone(),
        },
    );

    // Fire-and-forget: errors are persisted to the row + emitted as
    // followup-error events by the generator itself.
    //
    // Pass `followup_id` in explicitly so a later `create_pending_followup`
    // call (which replaces the row for this meeting) can't redirect this
    // task's writes onto a newer row — each task stays pinned to its own id.
    let app_clone = app.clone();
    let meeting_id_clone = meeting_id.clone();
    let followup_id_clone = followup_id.clone();
    tokio::spawn(async move {
        let generator = FollowupGenerator::new(pool, app_clone);
        if let Err(e) = generator
            .generate(&meeting_id_clone, &followup_id_clone)
            .await
        {
            log::warn!(
                "[followup] generate task ended with error for {meeting_id_clone} (followup {followup_id_clone}): {e:#}"
            );
        }
    });

    Ok(followup_id)
}

/// Look up the (single) follow-up associated with a meeting. Returns `null`
/// if no generation has ever been started for it.
///
/// Used by the dialog when it opens (e.g. user reopened a past meeting and
/// we need to hydrate the current draft state).
#[tauri::command]
pub async fn get_followup(
    state: State<'_, AppState>,
    meeting_id: String,
) -> Result<Option<FollowupView>, String> {
    let pool = state.db_manager.pool();

    let row = FollowupRepository::get_by_meeting_id(pool, &meeting_id)
        .await
        .map_err(|e| format!("failed to load followup: {e}"))?;

    Ok(row.map(row_to_view))
}

/// Persist user edits from the follow-up dialog. Called debounced from the
/// frontend on every change to subject / recipients / body.
///
/// Recipients are passed as a typed list; we serialise to JSON for storage
/// here so the frontend never has to think about the on-disk shape.
#[tauri::command]
pub async fn update_followup(
    state: State<'_, AppState>,
    followup_id: String,
    subject: String,
    recipients: Vec<FollowupRecipient>,
    body_markdown: String,
) -> Result<bool, String> {
    let pool = state.db_manager.pool();

    let recipients_json = serde_json::to_string(&recipients)
        .map_err(|e| format!("failed to serialise recipients: {e}"))?;

    FollowupRepository::update_followup_user_edit(
        pool,
        &followup_id,
        &subject,
        &recipients_json,
        &body_markdown,
    )
    .await
    .map_err(|e| format!("failed to update followup: {e}"))
}

/// Flip a follow-up to `sent`. Idempotent — calling multiple times is safe;
/// `sent_at` is set on the first call only.
///
/// Triggered by the frontend when the user hits Copy or Open in Mail. We
/// treat both as "the user took action on the draft", which is the closest
/// signal of "sent" we have without an SMTP integration.
#[tauri::command]
pub async fn mark_followup_sent(
    state: State<'_, AppState>,
    followup_id: String,
) -> Result<bool, String> {
    let pool = state.db_manager.pool();

    FollowupRepository::mark_sent(pool, &followup_id)
        .await
        .map_err(|e| format!("failed to mark followup sent: {e}"))
}
