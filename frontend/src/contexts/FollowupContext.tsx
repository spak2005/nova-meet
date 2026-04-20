'use client';

/**
 * FollowupContext
 *
 * App-wide state + actions for the post-meeting follow-up dialog.
 *
 * Owns:
 *   - which meeting's follow-up the dialog should display (if any)
 *   - the currently-known persisted FollowupView
 *   - the last error from a failed generation
 *
 * The Tauri events emitted by `followup/generator.rs` are subscribed to once,
 * here, so all consumers get a consistent view without each component
 * needing to set up its own listeners.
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
  followupService,
  type FollowupRecipient,
  type FollowupView,
} from '@/services/followupService';

interface FollowupContextValue {
  isOpen: boolean;
  activeMeetingId: string | null;
  followup: FollowupView | null;
  errorMessage: string | null;

  /** Open the dialog for a meeting. Hydrates `followup` from the DB. */
  open: (meetingId: string) => Promise<void>;
  /** Close the dialog. Does NOT cancel an in-flight generation. */
  close: () => void;
  /** Kick off generation for a meeting and open the dialog. */
  generate: (meetingId: string) => Promise<void>;
  /** Persist user edits (typically called debounced). */
  update: (args: {
    subject: string;
    recipients: FollowupRecipient[];
    bodyMarkdown: string;
  }) => Promise<void>;
  /** Mark the current draft as sent (Copy / Open in Mail). */
  markSent: () => Promise<void>;
}

const FollowupContext = createContext<FollowupContextValue | undefined>(undefined);

export function FollowupProvider({ children }: { children: React.ReactNode }) {
  const [isOpen, setIsOpen] = useState(false);
  const [activeMeetingId, setActiveMeetingId] = useState<string | null>(null);
  const [followup, setFollowup] = useState<FollowupView | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // The latest meeting id, exposed via ref so event handlers (which capture
  // closures) can compare against the current value without re-subscribing.
  const activeMeetingIdRef = useRef<string | null>(null);
  useEffect(() => {
    activeMeetingIdRef.current = activeMeetingId;
  }, [activeMeetingId]);

  const refresh = useCallback(async (meetingId: string) => {
    try {
      const row = await followupService.get(meetingId);
      setFollowup(row);
    } catch (err) {
      console.error('[FollowupContext] refresh failed', err);
    }
  }, []);

  const open = useCallback(
    async (meetingId: string) => {
      setActiveMeetingId(meetingId);
      setIsOpen(true);
      setErrorMessage(null);
      await refresh(meetingId);
    },
    [refresh],
  );

  const close = useCallback(() => {
    setIsOpen(false);
  }, []);

  const generate = useCallback(
    async (meetingId: string) => {
      setActiveMeetingId(meetingId);
      setIsOpen(true);
      setErrorMessage(null);
      try {
        await followupService.generate(meetingId);
        // The Rust side will emit `followup-generating` synchronously and
        // we'll hydrate from there; no need to wait.
      } catch (err) {
        console.error('[FollowupContext] generate failed', err);
        setErrorMessage(String(err));
      }
    },
    [],
  );

  const update = useCallback(
    async (args: {
      subject: string;
      recipients: FollowupRecipient[];
      bodyMarkdown: string;
    }) => {
      const current = followup;
      if (!current) return;
      try {
        await followupService.update({
          followupId: current.id,
          subject: args.subject,
          recipients: args.recipients,
          bodyMarkdown: args.bodyMarkdown,
        });
        // Optimistically reflect the edit locally so UI stays in sync without
        // a round trip.
        setFollowup({
          ...current,
          subject: args.subject,
          recipients: args.recipients,
          bodyMarkdown: args.bodyMarkdown,
        });
      } catch (err) {
        console.error('[FollowupContext] update failed', err);
      }
    },
    [followup],
  );

  const markSent = useCallback(async () => {
    const current = followup;
    if (!current) return;
    try {
      await followupService.markSent(current.id);
      setFollowup({ ...current, status: 'sent', sentAt: new Date().toISOString() });
    } catch (err) {
      console.error('[FollowupContext] markSent failed', err);
    }
  }, [followup]);

  // Wire up backend events once. Each event is filtered to the currently-open
  // meeting; events for other meetings are ignored (they may still be in
  // flight from a previous recording).
  useEffect(() => {
    // `unlisteners` is populated asynchronously below. If the provider
    // unmounts before `setup()` finishes (fast nav, StrictMode double-mount,
    // HMR) the cleanup closure may run while the awaits are still in flight.
    // Without a cancelled flag those listener registrations would complete
    // *after* cleanup and leak for the rest of the session — harmless in
    // dev, but leaks real memory across a long-lived production session.
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    // Attach a newly-registered unlistener, or immediately tear it down if
    // cleanup already ran for this effect.
    const attach = (off: () => void) => {
      if (cancelled) {
        try {
          off();
        } catch {
          /* noop */
        }
        return;
      }
      unlisteners.push(off);
    };

    const setup = async () => {
      const offGenerating = await followupService.onGenerating(async (payload) => {
        if (payload.meetingId !== activeMeetingIdRef.current) return;
        setErrorMessage(null);
        await refresh(payload.meetingId);
      });
      attach(offGenerating);

      const offReady = await followupService.onReady(async (payload) => {
        if (payload.meetingId !== activeMeetingIdRef.current) return;
        await refresh(payload.meetingId);
      });
      attach(offReady);

      const offError = await followupService.onError(async (payload) => {
        if (payload.meetingId !== activeMeetingIdRef.current) return;
        setErrorMessage(payload.message);
        await refresh(payload.meetingId);
      });
      attach(offError);

      // `followup-empty` is a terminal state, not an error. Clear any
      // stale error message from a previous run and re-hydrate; the
      // dialog will pick up `status: 'empty'` from the persisted row and
      // render the friendly "no speech captured" body instead of the
      // error body.
      const offEmpty = await followupService.onEmpty(async (payload) => {
        if (payload.meetingId !== activeMeetingIdRef.current) return;
        setErrorMessage(null);
        await refresh(payload.meetingId);
      });
      attach(offEmpty);
    };

    setup().catch((err) => {
      console.error('[FollowupContext] failed to set up listeners', err);
    });

    return () => {
      cancelled = true;
      for (const off of unlisteners) {
        try {
          off();
        } catch {
          /* noop */
        }
      }
    };
  }, [refresh]);

  const value = useMemo<FollowupContextValue>(
    () => ({
      isOpen,
      activeMeetingId,
      followup,
      errorMessage,
      open,
      close,
      generate,
      update,
      markSent,
    }),
    [
      isOpen,
      activeMeetingId,
      followup,
      errorMessage,
      open,
      close,
      generate,
      update,
      markSent,
    ],
  );

  return <FollowupContext.Provider value={value}>{children}</FollowupContext.Provider>;
}

export function useFollowup(): FollowupContextValue {
  const ctx = useContext(FollowupContext);
  if (!ctx) {
    throw new Error('useFollowup must be used within a FollowupProvider');
  }
  return ctx;
}
