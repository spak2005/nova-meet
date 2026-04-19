'use client';

/**
 * FollowupActions
 *
 * Bottom-of-dialog action row for the ready state. v0 ways to send:
 *
 *   - Copy            puts subject + recipient list + body on the clipboard
 *
 * Open in Mail lands in A44.
 *
 * Each action also flips the follow-up to `sent` (via `onSent`) since
 * either path implies the user is taking it from here.
 */

import { Copy } from 'lucide-react';
import { toast } from 'sonner';

import { Button } from '@/components/ui/button';
import type { FollowupRecipient } from '@/services/followupService';

interface FollowupActionsProps {
  subject: string;
  recipients: FollowupRecipient[];
  bodyMarkdown: string;
  onSent: () => void;
}

export function FollowupActions({
  subject,
  recipients,
  bodyMarkdown,
  onSent,
}: FollowupActionsProps) {
  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(
        buildClipboardText({ subject, recipients, bodyMarkdown }),
      );
      toast.success('Follow-up copied to clipboard');
      onSent();
    } catch (err) {
      console.error('[FollowupActions] copy failed', err);
      toast.error('Could not copy to clipboard');
    }
  };

  return (
    <div className="flex items-center justify-end gap-2">
      <Button variant="outline" size="sm" onClick={handleCopy}>
        <Copy className="mr-1.5 h-3.5 w-3.5" />
        Copy
      </Button>
    </div>
  );
}

// ---------- formatters --------------------------------------------------

interface FormatArgs {
  subject: string;
  recipients: FollowupRecipient[];
  bodyMarkdown: string;
}

function buildClipboardText({ subject, recipients, bodyMarkdown }: FormatArgs): string {
  const to = recipients
    .map((r) => (r.email ? `${r.name} <${r.email}>` : r.name))
    .join(', ');
  return [
    to ? `To: ${to}` : null,
    subject ? `Subject: ${subject}` : null,
    '',
    bodyMarkdown,
  ]
    .filter((line) => line !== null)
    .join('\n');
}
