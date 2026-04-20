'use client';

/**
 * useFollowupAutoTrigger
 *
 * Wired into the recording post-processing layer. After a meeting is saved
 * to the DB, dispatches a `meeting-saved` window CustomEvent with the new
 * meeting id; this hook listens for that event and immediately kicks off
 * follow-up generation, which in turn opens the FollowupDialog.
 *
 * The whole point of the product flow is "user records, user gets the
 * draft, with no extra clicks" — that "no extra clicks" property lives
 * here.
 */

import { useEffect } from 'react';

import {
  MEETING_SAVED_EVENT,
  type MeetingSavedEventDetail,
} from '@/constants/events';
import { useFollowup } from '@/contexts/FollowupContext';

export function useFollowupAutoTrigger() {
  const { generate } = useFollowup();

  useEffect(() => {
    const handler = (event: Event) => {
      const detail = (event as CustomEvent<MeetingSavedEventDetail>).detail;
      if (!detail?.meetingId) {
        console.warn('[useFollowupAutoTrigger] meeting-saved event missing meetingId');
        return;
      }
      console.log('[useFollowupAutoTrigger] auto-triggering followup for', detail.meetingId);
      generate(detail.meetingId).catch((err) => {
        console.error('[useFollowupAutoTrigger] generate failed', err);
      });
    };

    window.addEventListener(MEETING_SAVED_EVENT, handler);
    return () => {
      window.removeEventListener(MEETING_SAVED_EVENT, handler);
    };
  }, [generate]);
}
