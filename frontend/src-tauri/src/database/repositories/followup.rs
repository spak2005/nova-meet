use chrono::Utc;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::database::models::{FollowupStatus, MeetingFollowup};

/// Repository for the `meeting_followups` table. One follow-up per meeting,
/// in v0; the meeting_id column has a UNIQUE constraint.
pub struct FollowupRepository;

impl FollowupRepository {
    /// Insert a brand-new follow-up row in the `generating` state. Returns
    /// the row id (uuid v4) so the caller can correlate streaming events.
    ///
    /// If a row already exists for this meeting (e.g. user re-recorded over
    /// the same meeting id), it is replaced atomically; the old draft is
    /// dropped because v0 has no regeneration UI.
    pub async fn create_pending_followup(
        pool: &SqlitePool,
        meeting_id: &str,
    ) -> Result<String, sqlx::Error> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO meeting_followups (
                id, meeting_id, status, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(meeting_id) DO UPDATE SET
                id              = excluded.id,
                status          = excluded.status,
                subject         = NULL,
                recipients_json = NULL,
                body_markdown   = NULL,
                action_items_json = NULL,
                error_message   = NULL,
                prompt_version  = NULL,
                model           = NULL,
                created_at      = excluded.created_at,
                updated_at      = excluded.updated_at,
                sent_at         = NULL
            "#,
        )
        .bind(&id)
        .bind(meeting_id)
        .bind(FollowupStatus::Generating.as_str())
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;

        Ok(id)
    }

    /// Mark a follow-up as successfully generated and persist the model's
    /// structured output. Called by FollowupGenerator (A17+) on the `done`
    /// SSE event from the backend.
    pub async fn update_followup_ready(
        pool: &SqlitePool,
        id: &str,
        subject: &str,
        recipients_json: &str,
        body_markdown: &str,
        action_items_json: &str,
        prompt_version: &str,
        model: &str,
    ) -> Result<bool, sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let result = sqlx::query(
            r#"
            UPDATE meeting_followups SET
                status            = ?,
                subject           = ?,
                recipients_json   = ?,
                body_markdown     = ?,
                action_items_json = ?,
                prompt_version    = ?,
                model             = ?,
                error_message     = NULL,
                updated_at        = ?
            WHERE id = ?
            "#,
        )
        .bind(FollowupStatus::Ready.as_str())
        .bind(subject)
        .bind(recipients_json)
        .bind(body_markdown)
        .bind(action_items_json)
        .bind(prompt_version)
        .bind(model)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Mark a follow-up as failed. Used when the proxy or OpenAI itself
    /// errors out. The user gets a "Try again" affordance based on this row.
    pub async fn update_followup_error(
        pool: &SqlitePool,
        id: &str,
        error_message: &str,
    ) -> Result<bool, sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let result = sqlx::query(
            r#"
            UPDATE meeting_followups SET
                status        = ?,
                error_message = ?,
                updated_at    = ?
            WHERE id = ?
            "#,
        )
        .bind(FollowupStatus::Error.as_str())
        .bind(error_message)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Flip a follow-up to `empty` — the terminal state for meetings whose
    /// transcript didn't clear the pre-flight quality check. No LLM call was
    /// made, so there's no draft and no error message to store; the only
    /// update is the status + updated_at.
    ///
    /// Returns `false` (and skips) when the row has already been replaced by
    /// a newer generation run, to avoid overwriting fresher state (same
    /// pattern as `update_followup_ready` / `update_followup_error`).
    pub async fn update_followup_empty(
        pool: &SqlitePool,
        id: &str,
    ) -> Result<bool, sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let result = sqlx::query(
            r#"
            UPDATE meeting_followups SET
                status        = ?,
                error_message = NULL,
                updated_at    = ?
            WHERE id = ?
            "#,
        )
        .bind(FollowupStatus::Empty.as_str())
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Look up the (single) follow-up for a meeting. Returns `None` if no
    /// generation has ever been started for it.
    pub async fn get_by_meeting_id(
        pool: &SqlitePool,
        meeting_id: &str,
    ) -> Result<Option<MeetingFollowup>, sqlx::Error> {
        let row = sqlx::query_as::<_, MeetingFollowup>(
            "SELECT * FROM meeting_followups WHERE meeting_id = ?",
        )
        .bind(meeting_id)
        .fetch_optional(pool)
        .await?;

        Ok(row)
    }

    /// Persist user edits from the follow-up dialog. Called debounced from
    /// the frontend on every change to subject / recipients / body.
    ///
    /// Does NOT change `status`: if the user edits a `ready` draft it stays
    /// `ready`. If they edit one that was previously marked `sent`, that
    /// flips back to `ready` so the row reflects the freshest user intent.
    pub async fn update_followup_user_edit(
        pool: &SqlitePool,
        id: &str,
        subject: &str,
        recipients_json: &str,
        body_markdown: &str,
    ) -> Result<bool, sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let result = sqlx::query(
            r#"
            UPDATE meeting_followups SET
                subject         = ?,
                recipients_json = ?,
                body_markdown   = ?,
                status          = CASE WHEN status = ? THEN ? ELSE status END,
                updated_at      = ?
            WHERE id = ?
            "#,
        )
        .bind(subject)
        .bind(recipients_json)
        .bind(body_markdown)
        .bind(FollowupStatus::Sent.as_str())
        .bind(FollowupStatus::Ready.as_str())
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Flip a follow-up to `sent` and stamp sent_at. Called when the user
    /// hits Copy or Open in Mail. Idempotent.
    pub async fn mark_sent(pool: &SqlitePool, id: &str) -> Result<bool, sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let result = sqlx::query(
            r#"
            UPDATE meeting_followups SET
                status     = ?,
                sent_at    = COALESCE(sent_at, ?),
                updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(FollowupStatus::Sent.as_str())
        .bind(&now)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }
}
