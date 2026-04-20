'use client';

/**
 * useCheckpointAutoTrigger
 *
 * Mirrors `useFollowupAutoTrigger`. Listens for the `meeting-saved`
 * CustomEvent dispatched by the recording post-processing layer and fires
 * checkpoint extraction for the newly-saved meeting. The Checkpoints card
 * slides in from the top-right automatically; no user click required.
 */

import { useEffect } from 'react';

import { useCheckpoints } from '@/contexts/CheckpointContext';
import {
  MEETING_SAVED_EVENT,
  type MeetingSavedEventDetail,
} from '@/hooks/useFollowupAutoTrigger';

export function useCheckpointAutoTrigger() {
  const { generate } = useCheckpoints();

  useEffect(() => {
    const handler = (event: Event) => {
      const detail = (event as CustomEvent<MeetingSavedEventDetail>).detail;
      if (!detail?.meetingId) {
        console.warn('[useCheckpointAutoTrigger] meeting-saved event missing meetingId');
        return;
      }
      console.log('[useCheckpointAutoTrigger] auto-triggering checkpoints for', detail.meetingId);
      generate(detail.meetingId).catch((err) => {
        console.error('[useCheckpointAutoTrigger] generate failed', err);
      });
    };

    window.addEventListener(MEETING_SAVED_EVENT, handler);
    return () => {
      window.removeEventListener(MEETING_SAVED_EVENT, handler);
    };
  }, [generate]);
}
