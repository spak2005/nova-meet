/**
 * Shared window CustomEvent names used across the frontend.
 *
 * Centralized here so dispatchers and listeners refer to a single source of
 * truth. A typo in the event name silently breaks the flow (the listener
 * never fires, no error) — keeping these constants imported in both places
 * means a rename propagates or a typo fails the build, not production.
 */

/**
 * Dispatched by useRecordingStop immediately after a completed meeting has
 * been saved to the DB. Consumed by useFollowupAutoTrigger and
 * useCheckpointAutoTrigger to kick off post-meeting processing.
 *
 * Payload shape: { detail: { meetingId: string } }  (see MeetingSavedEventDetail)
 */
export const MEETING_SAVED_EVENT = 'meeting-saved';

/** Event detail shape carried by MEETING_SAVED_EVENT. */
export interface MeetingSavedEventDetail {
  meetingId: string;
}
