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

import React from 'react';

import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { useFollowup } from '@/contexts/FollowupContext';
import { FollowupGenerating } from './FollowupGenerating';

export function FollowupDialog() {
  const { isOpen, close, followup, generatingPreview, errorMessage } = useFollowup();

  // Treat "no followup row yet" as the generating state — the row will
  // appear momentarily once the create_pending_followup INSERT lands and
  // the followup-generating event fires.
  const status = followup?.status ?? 'generating';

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
        {status === 'ready' && (
          <div className="py-6 text-sm text-muted-foreground">
            Draft ready (UI lands in A40).
          </div>
        )}
        {status === 'error' && (
          <div className="py-6 text-sm text-muted-foreground">
            Something went wrong{errorMessage ? `: ${errorMessage}` : '.'}
          </div>
        )}
        {status === 'sent' && (
          <div className="py-6 text-sm text-muted-foreground">Already sent.</div>
        )}
      </DialogContent>
    </Dialog>
  );
}
