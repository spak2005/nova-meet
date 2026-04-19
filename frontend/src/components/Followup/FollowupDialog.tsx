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

        {/* Per-state body lands in A38 (generating), A40 (ready), A42 (error).
            For A36 we render a placeholder so the shell is visibly wired up. */}
        <div className="py-6 text-sm text-muted-foreground">
          {status === 'generating' && <span>Drafting your follow-up…</span>}
          {status === 'ready' && <span>Draft ready (UI lands in A40).</span>}
          {status === 'error' && (
            <span>Something went wrong{errorMessage ? `: ${errorMessage}` : '.'}</span>
          )}
          {status === 'sent' && <span>Already sent.</span>}
          {generatingPreview && (
            <pre className="mt-3 max-h-32 overflow-auto whitespace-pre-wrap text-[11px] text-muted-foreground/70">
              {generatingPreview}
            </pre>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
