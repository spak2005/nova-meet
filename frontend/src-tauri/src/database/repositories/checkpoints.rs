//! Repository for the post-meeting checkpoints tables.
//!
//! Two tables:
//!   - `meeting_checkpoint_jobs`  one row per meeting, tracks generation +
//!                                dismissal state
//!   - `meeting_checkpoints`      N rows per meeting, one per item
//!
//! This mirrors [`FollowupRepository`](super::followup::FollowupRepository)
//! in shape but splits into two tables because checkpoints are a list, not
//! a single draft.

use chrono::Utc;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::database::models::{
    CheckpointJobStatus, MeetingCheckpoint, MeetingCheckpointJob,
};

pub struct CheckpointRepository;

/// Shape of a single checkpoint as it arrives from the proxy, before we
/// assign it an id / order_index. Kept as a plain tuple-like struct so the
/// repo isn't coupled to the proxy wire types module.
#[derive(Debug, Clone)]
pub struct CheckpointInput {
    pub owner: Option<String>,
    pub task: String,
    pub due: Option<String>,
}

impl CheckpointRepository {
    /// Insert a brand-new job row in the `generating` state. Returns the
    /// row id (uuid v4).
    ///
    /// If a row already exists for this meeting it is replaced atomically;
    /// `dismissed_at` is cleared so the card can re-appear after a regen.
    pub async fn create_pending_job(
        pool: &SqlitePool,
        meeting_id: &str,
    ) -> Result<String, sqlx::Error> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO meeting_checkpoint_jobs (
                id, meeting_id, status, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(meeting_id) DO UPDATE SET
                id             = excluded.id,
                status         = excluded.status,
                error_message  = NULL,
                prompt_version = NULL,
                model          = NULL,
                dismissed_at   = NULL,
                created_at     = excluded.created_at,
                updated_at     = excluded.updated_at
            "#,
        )
        .bind(&id)
        .bind(meeting_id)
        .bind(CheckpointJobStatus::Generating.as_str())
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;

        Ok(id)
    }

    /// Mark a job as successfully generated. The caller has already
    /// replaced the `meeting_checkpoints` rows via
    /// [`replace_checkpoints_for_meeting`].
    pub async fn update_job_ready(
        pool: &SqlitePool,
        id: &str,
        prompt_version: &str,
        model: &str,
    ) -> Result<bool, sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let result = sqlx::query(
            r#"
            UPDATE meeting_checkpoint_jobs SET
                status         = ?,
                prompt_version = ?,
                model          = ?,
                error_message  = NULL,
                updated_at     = ?
            WHERE id = ?
            "#,
        )
        .bind(CheckpointJobStatus::Ready.as_str())
        .bind(prompt_version)
        .bind(model)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Mark a job as failed. Used when the proxy or OpenAI errors out.
    pub async fn update_job_error(
        pool: &SqlitePool,
        id: &str,
        error_message: &str,
    ) -> Result<bool, sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let result = sqlx::query(
            r#"
            UPDATE meeting_checkpoint_jobs SET
                status        = ?,
                error_message = ?,
                updated_at    = ?
            WHERE id = ?
            "#,
        )
        .bind(CheckpointJobStatus::Error.as_str())
        .bind(error_message)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Flip a job to `empty` — the terminal state for meetings whose
    /// transcript didn't clear the pre-flight quality check. No LLM call was
    /// made and no checkpoint rows exist; the card renders a "nothing to
    /// pull out" state instead of an error.
    pub async fn update_job_empty(
        pool: &SqlitePool,
        id: &str,
    ) -> Result<bool, sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let result = sqlx::query(
            r#"
            UPDATE meeting_checkpoint_jobs SET
                status        = ?,
                error_message = NULL,
                updated_at    = ?
            WHERE id = ?
            "#,
        )
        .bind(CheckpointJobStatus::Empty.as_str())
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Look up the (single) job for a meeting. Returns `None` if no
    /// generation has ever been started for it.
    pub async fn get_job_by_meeting(
        pool: &SqlitePool,
        meeting_id: &str,
    ) -> Result<Option<MeetingCheckpointJob>, sqlx::Error> {
        sqlx::query_as::<_, MeetingCheckpointJob>(
            "SELECT * FROM meeting_checkpoint_jobs WHERE meeting_id = ?",
        )
        .bind(meeting_id)
        .fetch_optional(pool)
        .await
    }

    /// Atomically replace the checkpoint items for a meeting with a fresh
    /// list. Preserves no state across the swap — regeneration resets
    /// `done` / order. Callers should not rely on regeneration preserving
    /// user checkoffs (v1 has no regeneration UI).
    ///
    /// Order is assigned from the slice index so the UI renders items in
    /// the order the model emitted them.
    pub async fn replace_checkpoints_for_meeting(
        pool: &SqlitePool,
        meeting_id: &str,
        items: &[CheckpointInput],
    ) -> Result<(), sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let mut tx = pool.begin().await?;

        sqlx::query("DELETE FROM meeting_checkpoints WHERE meeting_id = ?")
            .bind(meeting_id)
            .execute(&mut *tx)
            .await?;

        for (idx, item) in items.iter().enumerate() {
            let id = Uuid::new_v4().to_string();
            sqlx::query(
                r#"
                INSERT INTO meeting_checkpoints (
                    id, meeting_id, owner, task, due, done, order_index, created_at
                ) VALUES (?, ?, ?, ?, ?, 0, ?, ?)
                "#,
            )
            .bind(&id)
            .bind(meeting_id)
            .bind(item.owner.as_deref())
            .bind(&item.task)
            .bind(item.due.as_deref())
            .bind(idx as i64)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await
    }

    /// List checkpoints for a meeting, ordered as the model emitted them.
    pub async fn list_by_meeting(
        pool: &SqlitePool,
        meeting_id: &str,
    ) -> Result<Vec<MeetingCheckpoint>, sqlx::Error> {
        sqlx::query_as::<_, MeetingCheckpoint>(
            r#"
            SELECT * FROM meeting_checkpoints
             WHERE meeting_id = ?
             ORDER BY order_index ASC
            "#,
        )
        .bind(meeting_id)
        .fetch_all(pool)
        .await
    }

    /// Flip the `done` flag for a single checkpoint. Idempotent.
    pub async fn set_done(
        pool: &SqlitePool,
        id: &str,
        done: bool,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE meeting_checkpoints SET done = ? WHERE id = ?",
        )
        .bind(if done { 1_i64 } else { 0_i64 })
        .bind(id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// Stamp `dismissed_at` on the job row so the card won't re-appear for
    /// this meeting. Idempotent; once dismissed, repeated calls are no-ops.
    pub async fn mark_dismissed(
        pool: &SqlitePool,
        meeting_id: &str,
    ) -> Result<bool, sqlx::Error> {
        let now = Utc::now().to_rfc3339();

        let result = sqlx::query(
            r#"
            UPDATE meeting_checkpoint_jobs SET
                dismissed_at = COALESCE(dismissed_at, ?),
                updated_at   = ?
            WHERE meeting_id = ?
            "#,
        )
        .bind(&now)
        .bind(&now)
        .bind(meeting_id)
        .execute(pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }
}
