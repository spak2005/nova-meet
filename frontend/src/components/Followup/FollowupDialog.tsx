'use client';

/**
 * FollowupDialog
 *
 * Centered modal that shows the post-meeting follow-up draft. Auto-opened
 * by `useFollowupAutoTrigger` as soon as a meeting is saved; can also be
 * reopened manually for any past meeting.
 *
 * Renders one of three states based on `followup.status`:
 *   - generating   spinner + rotating phase messages (A38)
 *   - ready        editable subject / recipients / body (A40)
 *   - error        message + retry button (A42)
 *
 * A36 is just the shell wired to FollowupContext.isOpen + a title.
 * Subsequent commits fill in the per-state content.
 */

import React, { useEffect, useRef, useState } from 'react';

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
import { FollowupError } from './FollowupError';
import { FollowupGenerating } from './FollowupGenerating';
import { FollowupReady } from './FollowupReady';

export function FollowupDialog() {
  const {
    isOpen,
    close,
    followup,
    activeMeetingId,
    generatingPreview,
    errorMessage,
    update,
    generate,
    markSent,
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

  useEffect(() => {
    if (!followup) return;
    setSubject(followup.subject ?? '');
    setRecipients(followup.recipients);
    setBodyMarkdown(followup.bodyMarkdown ?? '');
    // Reset the dirty flag whenever the persisted source-of-truth changes,
    // so the next render isn't immediately treated as a user edit.
    isDirtyRef.current = false;
  }, [followup?.id, followup?.status]);

  // ----- debounced auto-save ---------------------------------------------
  //
  // Any change to the local edit buffer flips a dirty flag; ~600ms after
  // the user stops typing, we push to the Rust update_followup command.
  // Skipped while in generating/error/sent states or before we have a row.
  const isDirtyRef = useRef(false);

  useEffect(() => {
    isDirtyRef.current = true;
  }, [subject, recipients, bodyMarkdown]);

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
            Drafted from the meeting you just recorded. Edit it however you like — your
            changes are saved automatically.
          </DialogDescription>
        </DialogHeader>

        {status === 'generating' && <FollowupGenerating preview={generatingPreview} />}
        {status === 'ready' && followup && (
          <>
            <FollowupReady
              subject={subject}
              recipients={recipients}
              bodyMarkdown={bodyMarkdown}
              actionItems={followup.actionItems}
              onSubjectChange={setSubject}
              onRecipientsChange={setRecipients}
              onBodyChange={setBodyMarkdown}
            />
            <FollowupActions
              subject={subject}
              recipients={recipients}
              bodyMarkdown={bodyMarkdown}
              onSent={() => {
                markSent().catch((err) => {
                  console.error('[FollowupDialog] markSent failed', err);
                });
              }}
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
        {status === 'sent' && (
          <div className="py-6 text-sm text-muted-foreground">Already sent.</div>
        )}
      </DialogContent>
    </Dialog>
  );
}
