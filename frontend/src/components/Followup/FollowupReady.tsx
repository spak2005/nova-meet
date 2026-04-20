'use client';

/**
 * FollowupReady
 *
 * Ready-state body for the FollowupDialog. Renders the draft as two
 * editable fields:
 *
 *   - Subject
 *   - Body         (markdown, plaintext editing for v0)
 *
 * Recipients are NOT shown in the UI — the model still drafts them and
 * they're persisted to the DB with the rest of the draft, but the v0
 * UX is a simple subject + body surface that the user copies and pastes
 * into their existing mail thread.
 *
 * Action items are not editable for v0; they're surfaced read-only beneath
 * the body so the user can glance at them while editing.
 */

import { Copy } from 'lucide-react';
import { toast } from 'sonner';

import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import type { FollowupActionItem } from '@/services/followupService';

interface FollowupReadyProps {
  subject: string;
  bodyMarkdown: string;
  actionItems: FollowupActionItem[];
  onSubjectChange: (subject: string) => void;
  onBodyChange: (body: string) => void;
}

export function FollowupReady({
  subject,
  bodyMarkdown,
  actionItems,
  onSubjectChange,
  onBodyChange,
}: FollowupReadyProps) {
  return (
    <div className="flex flex-col gap-4 py-2">
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="followup-subject" className="text-xs uppercase tracking-wide">
          Subject
        </Label>
        <div className="relative">
          <Input
            id="followup-subject"
            value={subject}
            onChange={(e) => onSubjectChange(e.target.value)}
            className="pr-9"
          />
          <button
            type="button"
            aria-label="Copy subject"
            onClick={() => copyToClipboard(subject, 'Subject copied')}
            className="absolute right-1.5 top-1/2 -translate-y-1/2 rounded p-1.5 text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus:outline-none focus:ring-1 focus:ring-ring"
          >
            <Copy className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      <div className="flex flex-col gap-1.5">
        <Label htmlFor="followup-body" className="text-xs uppercase tracking-wide">
          Message
        </Label>
        <div className="relative">
          <Textarea
            id="followup-body"
            value={bodyMarkdown}
            rows={10}
            className="resize-y pr-9 font-sans text-sm leading-relaxed"
            onChange={(e) => onBodyChange(e.target.value)}
          />
          <button
            type="button"
            aria-label="Copy message"
            onClick={() => copyToClipboard(bodyMarkdown, 'Message copied')}
            className="absolute right-1.5 top-1.5 rounded p-1.5 text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus:outline-none focus:ring-1 focus:ring-ring"
          >
            <Copy className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {actionItems.length > 0 && (
        <div className="rounded-md border border-border/60 bg-muted/30 p-3">
          <p className="mb-1.5 text-xs font-medium uppercase tracking-wide text-muted-foreground">
            Action items
          </p>
          <ul className="space-y-1 text-xs text-muted-foreground">
            {actionItems.map((item, i) => (
              <li key={i} className="flex flex-wrap gap-1">
                {item.owner && <span className="font-medium text-foreground">{item.owner}:</span>}
                <span>{item.task}</span>
                {item.due && <span className="text-muted-foreground/80">— {item.due}</span>}
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

/** Per-field copy helper. Does NOT change the followup status — the user
 *  is just lifting text out of the draft, not declaring it sent. */
async function copyToClipboard(text: string, successMessage: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast.success(successMessage);
  } catch (err) {
    console.error('[FollowupReady] copy failed', err);
    toast.error('Could not copy to clipboard');
  }
}
