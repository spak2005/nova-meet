'use client';

/**
 * FollowupActions
 *
 * Bottom-of-dialog action row for the ready state. v0 actions:
 *
 *   - Open in Mail    builds a `mailto:` URL and hands it to the OS handler
 *
 * Per-field copying lives in FollowupReady (next to each input), not here.
 */

import { Mail } from 'lucide-react';
import { toast } from 'sonner';

import { openUrl } from '@tauri-apps/plugin-opener';

import { Button } from '@/components/ui/button';
import type { FollowupRecipient } from '@/services/followupService';

interface FollowupActionsProps {
  subject: string;
  recipients: FollowupRecipient[];
  bodyMarkdown: string;
}

export function FollowupActions({
  subject,
  recipients,
  bodyMarkdown,
}: FollowupActionsProps) {
  const handleOpenInMail = async () => {
    try {
      const url = buildMailtoUrl({ subject, recipients, bodyMarkdown });
      // tauri-plugin-opener forwards the URL to the OS, which dispatches it
      // to the default mail handler. Plain `window.location.href = mailto:...`
      // doesn't work inside the Tauri webview because the webview treats it
      // as an in-frame navigation rather than an external URL.
      await openUrl(url);
    } catch (err) {
      console.error('[FollowupActions] open in mail failed', err);
      toast.error('Could not open mail app');
    }
  };

  return (
    <div className="flex items-center justify-end gap-2">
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
