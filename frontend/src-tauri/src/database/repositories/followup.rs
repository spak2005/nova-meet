use sqlx::SqlitePool;

use crate::database::models::MeetingFollowup;

/// Repository for the `meeting_followups` table. One follow-up per meeting,
/// in v0; the meeting_id column has a UNIQUE constraint.
pub struct FollowupRepository;

impl FollowupRepository {
    /// Convenience: most callers only ever look up the latest follow-up by
    /// meeting id. Lives here so it can be filled in by A5.
    pub async fn get_by_meeting_id(
        _pool: &SqlitePool,
        _meeting_id: &str,
    ) -> Result<Option<MeetingFollowup>, sqlx::Error> {
        // Implemented in A5.
        unimplemented!("FollowupRepository::get_by_meeting_id lands in A5");
    }
}
