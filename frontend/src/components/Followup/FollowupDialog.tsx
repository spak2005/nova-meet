'use client';

/**
 * FollowupDialog
 *
 * Centered modal that shows the post-meeting follow-up draft. Auto-opened
 * by `useFollowupAutoTrigger` as soon as a meeting is saved; can also be
 * reopened manually for any past meeting.
 *
 * Renders one of three states based on `followup.status`:
 *   - generating   spinner + rotating phase messages
 *   - ready        editable subject + body, per-field copy buttons
 *   - error        message + retry button
 *
 * The dialog never auto-closes — the user always dismisses it themselves.
 * Status is never flipped to `sent` from the UI; copying or opening in
 * mail leaves the draft untouched so the user can return to it.
 */

import React, { useCallback, useEffect, useRef, useState } from 'react';

import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { useFollowup } from '@/contexts/FollowupContext';
import type { FollowupRecipient } from '@/services/followupService';
import { FollowupActions } from './FollowupActions';
import { FollowupEmpty } from './FollowupEmpty';
import { FollowupError } from './FollowupError';
import { FollowupGenerating } from './FollowupGenerating';
import { FollowupReady } from './FollowupReady';

export function FollowupDialog() {
  const {
    isOpen,
    close,
    followup,
    activeMeetingId,
    errorMessage,
    update,
    generate,
  } = useFollowup();

  // Treat "no followup row yet" as the generating state — the row will
  // appear momentarily once the create_pending_followup INSERT lands and
  // the followup-generating event fires.
  const status = followup?.status ?? 'generating';

  // Local edit buffer so typing stays snappy. Synced FROM the persisted
  // FollowupView whenever it changes (e.g. on first ready event); changes
  // flow back out via FollowupContext.update in A41.
  const [subject, setSubject] = useState('');
  const [recipients, setRecipients] = useState<FollowupRecipient[]>([]);
  const [bodyMarkdown, setBodyMarkdown] = useState('');

  // ----- debounced auto-save ---------------------------------------------
  //
  // Any user edit flips a dirty flag; ~600ms later we push to the Rust
  // update_followup command. Skipped while in generating/error/sent states
  // or before we have a row.
  //
  // The dirty flag is flipped *only* by the onChange handlers below, never
  // by the hydration effect. An earlier version flipped it in an effect on
  // [subject, recipients, bodyMarkdown]; that effect also fired on the
  // render caused by hydration itself, so every hydration immediately
  // re-dirtied the buffer and scheduled a useless save round-trip.
  const isDirtyRef = useRef(false);

  useEffect(() => {
    if (!followup) return;
    setSubject(followup.subject ?? '');
    setRecipients(followup.recipients);
    setBodyMarkdown(followup.bodyMarkdown ?? '');
    // Hydrated state mirrors the persisted row, so it's not "dirty" yet.
    isDirtyRef.current = false;
  }, [followup?.id, followup?.status]);

  const handleSubjectChange = useCallback((next: string) => {
    setSubject(next);
    isDirtyRef.current = true;
  }, []);

  const handleBodyChange = useCallback((next: string) => {
    setBodyMarkdown(next);
    isDirtyRef.current = true;
  }, []);

  useEffect(() => {
    if (!followup || followup.status !== 'ready') return;
    if (!isDirtyRef.current) return;

    const handle = window.setTimeout(() => {
      update({ subject, recipients, bodyMarkdown }).catch((err) => {
        console.error('[FollowupDialog] auto-save failed', err);
      });
      isDirtyRef.current = false;
    }, 600);

    return () => window.clearTimeout(handle);
  }, [subject, recipients, bodyMarkdown, followup, update]);

  return (
    <Dialog
      open={isOpen}
      onOpenChange={(open) => {
        if (!open) close();
      }}
    >
      <DialogContent className="max-w-xl">
        <DialogHeader>
          <DialogTitle>Follow-up email</DialogTitle>
          <DialogDescription>
            Drafted from the meeting you just recorded. Edit it however you like, your
            changes are saved automatically.
          </DialogDescription>
        </DialogHeader>

        {status === 'generating' && <FollowupGenerating />}
        {status === 'ready' && followup && (
          <>
            <FollowupReady
              subject={subject}
              bodyMarkdown={bodyMarkdown}
              actionItems={followup.actionItems}
              onSubjectChange={handleSubjectChange}
              onBodyChange={handleBodyChange}
            />
            <FollowupActions
              subject={subject}
              recipients={recipients}
              bodyMarkdown={bodyMarkdown}
            />
          </>
        )}
        {status === 'error' && (
          <FollowupError
            message={errorMessage ?? followup?.errorMessage ?? null}
            onRetry={() => {
              if (activeMeetingId) {
                generate(activeMeetingId).catch((err) => {
                  console.error('[FollowupDialog] retry failed', err);
                });
              }
            }}
          />
        )}
        {status === 'empty' && <FollowupEmpty />}
      </DialogContent>
    </Dialog>
  );
}
