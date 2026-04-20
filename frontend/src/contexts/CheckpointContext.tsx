'use client';

/**
 * CheckpointContext
 *
 * App-wide state + actions for the post-meeting checkpoints card.
 *
 * Owns:
 *   - which meeting the card currently represents (if any)
 *   - the job row + item list
 *   - whether the card is visible (collapsed pill) vs expanded panel vs hidden
 *
 * The Tauri events emitted by `checkpoints/generator.rs` are subscribed to
 * once, here, so all consumers get a consistent view without each component
 * setting up its own listeners. Mirrors `FollowupContext.tsx`.
 *
 * Visibility rules:
 *   - Card becomes visible when a `checkpoints-generating` event arrives
 *     for a meeting whose job is not dismissed.
 *   - Stays visible through `checkpoints-ready` / `checkpoints-error`.
 *   - Hidden after `dismiss()` (stamps dismissed_at on the job row).
 *   - Hidden if the job row's `dismissedAt` is non-null when hydrated.
 */

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';

import {
  checkpointService,
  type CheckpointJobView,
  type CheckpointView,
} from '@/services/checkpointService';

interface CheckpointContextValue {
  isVisible: boolean;
  isExpanded: boolean;
  activeMeetingId: string | null;
  job: CheckpointJobView | null;
  items: CheckpointView[];

  /** Toggle the expanded panel. */
  expand: () => void;
  collapse: () => void;
  /** Hide the card and persist dismissal on the job row. */
  dismiss: () => Promise<void>;
  /** Kick off generation for a meeting. Causes the card to appear. */
  generate: (meetingId: string) => Promise<void>;
  /** Open / restore the card for a past meeting (e.g. sidebar click). */
  openForMeeting: (meetingId: string) => Promise<void>;
  /** Flip a single item's done flag with optimistic update. */
  toggleDone: (checkpointId: string, done: boolean) => Promise<void>;
}

const CheckpointContext = createContext<CheckpointContextValue | undefined>(
  undefined,
);

export function CheckpointProvider({ children }: { children: React.ReactNode }) {
  const [isVisible, setIsVisible] = useState(false);
  const [isExpanded, setIsExpanded] = useState(false);
  const [activeMeetingId, setActiveMeetingId] = useState<string | null>(null);
  const [job, setJob] = useState<CheckpointJobView | null>(null);
  const [items, setItems] = useState<CheckpointView[]>([]);

  const activeMeetingIdRef = useRef<string | null>(null);
  useEffect(() => {
    activeMeetingIdRef.current = activeMeetingId;
  }, [activeMeetingId]);

  const refresh = useCallback(async (meetingId: string) => {
    try {
      const [loadedJob, loadedItems] = await Promise.all([
        checkpointService.getJob(meetingId),
        checkpointService.list(meetingId),
      ]);
      setJob(loadedJob);
      setItems(loadedItems);
      return loadedJob;
    } catch (err) {
      console.error('[CheckpointContext] refresh failed', err);
      return null;
    }
  }, []);

  const expand = useCallback(() => setIsExpanded(true), []);
  const collapse = useCallback(() => setIsExpanded(false), []);

  const dismiss = useCallback(async () => {
    const meetingId = activeMeetingIdRef.current;
    setIsVisible(false);
    setIsExpanded(false);
    if (!meetingId) return;
    try {
      await checkpointService.dismiss(meetingId);
    } catch (err) {
      console.error('[CheckpointContext] dismiss failed', err);
    }
  }, []);

  const generate = useCallback(
    async (meetingId: string) => {
      setActiveMeetingId(meetingId);
      setIsVisible(true);
      setIsExpanded(false);
      setItems([]);
      try {
        await checkpointService.generate(meetingId);
        // The Rust side will emit `checkpoints-generating` synchronously;
        // we'll hydrate from the event handler.
      } catch (err) {
        console.error('[CheckpointContext] generate failed', err);
      }
    },
    [],
  );

  const openForMeeting = useCallback(
    async (meetingId: string) => {
      setActiveMeetingId(meetingId);
      const loaded = await refresh(meetingId);
      // Don't auto-show dismissed cards; user re-opens via the sidebar
      // explicitly only if they want to, which means they want to see it.
      setIsVisible(true);
      setIsExpanded(Boolean(loaded && loaded.status === 'ready'));
    },
    [refresh],
  );

  const toggleDone = useCallback(
    async (checkpointId: string, done: boolean) => {
      // Optimistic: flip local state before the round trip so the checkbox
      // feels instant.
      setItems((prev) =>
        prev.map((it) => (it.id === checkpointId ? { ...it, done } : it)),
      );
      try {
        await checkpointService.toggleDone(checkpointId, done);
      } catch (err) {
        console.error('[CheckpointContext] toggleDone failed', err);
        // Roll back on failure.
        setItems((prev) =>
          prev.map((it) =>
            it.id === checkpointId ? { ...it, done: !done } : it,
          ),
        );
      }
    },
    [],
  );

  // Wire up backend events once. Events are filtered to the currently-active
  // meeting so stale events (e.g. from a prior recording) are ignored.
  useEffect(() => {
    const unlisteners: Array<() => void> = [];

    const setup = async () => {
      const offGenerating = await checkpointService.onGenerating(async (payload) => {
        if (payload.meetingId !== activeMeetingIdRef.current) return;
        setIsVisible(true);
        await refresh(payload.meetingId);
      });
      unlisteners.push(offGenerating);

      const offReady = await checkpointService.onReady(async (payload) => {
        if (payload.meetingId !== activeMeetingIdRef.current) return;
        await refresh(payload.meetingId);
      });
      unlisteners.push(offReady);

      const offError = await checkpointService.onError(async (payload) => {
        if (payload.meetingId !== activeMeetingIdRef.current) return;
        await refresh(payload.meetingId);
      });
      unlisteners.push(offError);

      // `checkpoints-empty` is a terminal state, not an error. Re-hydrate
      // so the panel picks up status='empty' and renders the friendly
      // body (added in a later commit) rather than the error body.
      const offEmpty = await checkpointService.onEmpty(async (payload) => {
        if (payload.meetingId !== activeMeetingIdRef.current) return;
        await refresh(payload.meetingId);
      });
      unlisteners.push(offEmpty);
    };

    setup().catch((err) => {
      console.error('[CheckpointContext] failed to set up listeners', err);
    });

    return () => {
      for (const off of unlisteners) {
        try {
          off();
        } catch {
          /* noop */
        }
      }
    };
  }, [refresh]);

  const value = useMemo<CheckpointContextValue>(
    () => ({
      isVisible,
      isExpanded,
      activeMeetingId,
      job,
      items,
      expand,
      collapse,
      dismiss,
      generate,
      openForMeeting,
      toggleDone,
    }),
    [
      isVisible,
      isExpanded,
      activeMeetingId,
      job,
      items,
      expand,
      collapse,
      dismiss,
      generate,
      openForMeeting,
      toggleDone,
    ],
  );

  return (
    <CheckpointContext.Provider value={value}>
      {children}
    </CheckpointContext.Provider>
  );
}

export function useCheckpoints(): CheckpointContextValue {
  const ctx = useContext(CheckpointContext);
  if (!ctx) {
    throw new Error('useCheckpoints must be used within a CheckpointProvider');
  }
  return ctx;
}
