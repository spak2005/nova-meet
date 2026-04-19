'use client';

/**
 * FollowupActions
 *
 * Bottom-of-dialog action row for the ready state. v0 ways to send:
 *
 *   - Copy            puts subject + recipient list + body on the clipboard
 *   - Open in Mail    builds a `mailto:` URL and hands it to the OS handler
 *
 * Each action also flips the follow-up to `sent` (via `onSent`) since
 * either path implies the user is taking it from here.
 */

import { Copy, Mail } from 'lucide-react';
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

  const handleOpenInMail = () => {
    try {
      const url = buildMailtoUrl({ subject, recipients, bodyMarkdown });
      // window.location works inside the Tauri webview and lets the OS
      // pick the user's default mail handler.
      window.location.href = url;
      onSent();
    } catch (err) {
      console.error('[FollowupActions] open in mail failed', err);
      toast.error('Could not open mail app');
    }
  };

  return (
    <div className="flex items-center justify-end gap-2">
      <Button variant="outline" size="sm" onClick={handleCopy}>
        <Copy className="mr-1.5 h-3.5 w-3.5" />
        Copy
      </Button>
      <Button size="sm" onClick={handleOpenInMail}>
        <Mail className="mr-1.5 h-3.5 w-3.5" />
        Open in Mail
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

function buildMailtoUrl({ subject, recipients, bodyMarkdown }: FormatArgs): string {
  // Only recipients WITH an email go in the mailto: address list — names
  // without addresses stay in the body (the user can fill those in).
  const addresses = recipients
    .filter((r) => r.email)
    .map((r) => r.email!)
    .join(',');

  const params = new URLSearchParams();
  if (subject) params.set('subject', subject);
  if (bodyMarkdown) params.set('body', bodyMarkdown);

  // URLSearchParams uses + for spaces; mail clients want %20.
  const query = params.toString().replace(/\+/g, '%20');
  return `mailto:${addresses}${query ? `?${query}` : ''}`;
}
