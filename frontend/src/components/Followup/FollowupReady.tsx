'use client';

/**
 * FollowupReady
 *
 * Ready-state body for the FollowupDialog. Renders the draft as three
 * editable fields:
 *
 *   - Recipients   (comma-separated "Name <email>" pairs)
 *   - Subject
 *   - Body         (markdown, plaintext editing for v0)
 *
 * For A40 this is purely local state — the parent owns the values and is
 * responsible for persistence. Debounced auto-save lands in A41.
 *
 * Action items are not editable for v0; they're surfaced read-only beneath
 * the body so the user can glance at them while editing.
 */

import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import type {
  FollowupActionItem,
  FollowupRecipient,
} from '@/services/followupService';

interface FollowupReadyProps {
  subject: string;
  recipients: FollowupRecipient[];
  bodyMarkdown: string;
  actionItems: FollowupActionItem[];
  onSubjectChange: (subject: string) => void;
  onRecipientsChange: (recipients: FollowupRecipient[]) => void;
  onBodyChange: (body: string) => void;
}

export function FollowupReady({
  subject,
  recipients,
  bodyMarkdown,
  actionItems,
  onSubjectChange,
  onRecipientsChange,
  onBodyChange,
}: FollowupReadyProps) {
  const recipientsString = recipientsToString(recipients);

  return (
    <div className="flex flex-col gap-4 py-2">
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="followup-recipients" className="text-xs uppercase tracking-wide">
          To
        </Label>
        <Input
          id="followup-recipients"
          value={recipientsString}
          placeholder="Alice <alice@example.com>, Bob"
          onChange={(e) => onRecipientsChange(parseRecipients(e.target.value))}
        />
        <p className="text-[11px] text-muted-foreground">
          Names without an email are kept — you can fill those in before sending.
        </p>
      </div>

      <div className="flex flex-col gap-1.5">
        <Label htmlFor="followup-subject" className="text-xs uppercase tracking-wide">
          Subject
        </Label>
        <Input
          id="followup-subject"
          value={subject}
          onChange={(e) => onSubjectChange(e.target.value)}
        />
      </div>

      <div className="flex flex-col gap-1.5">
        <Label htmlFor="followup-body" className="text-xs uppercase tracking-wide">
          Message
        </Label>
        <Textarea
          id="followup-body"
          value={bodyMarkdown}
          rows={10}
          className="resize-y font-sans text-sm leading-relaxed"
          onChange={(e) => onBodyChange(e.target.value)}
        />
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

// ---------- recipient (de)serialization ---------------------------------

function recipientsToString(recipients: FollowupRecipient[]): string {
  return recipients
    .map((r) => (r.email ? `${r.name} <${r.email}>` : r.name))
    .join(', ');
}

/**
 * Parse a comma-separated list of "Name <email>" entries. Lenient: bare
 * emails become `{ name: email-prefix, email }`, bare names become
 * `{ name, email: null }`. Empty entries are dropped.
 */
function parseRecipients(input: string): FollowupRecipient[] {
  return input
    .split(',')
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const angleMatch = part.match(/^(.*?)<\s*([^>\s]+)\s*>$/);
      if (angleMatch) {
        return {
          name: angleMatch[1].trim() || angleMatch[2],
          email: angleMatch[2],
        };
      }
      if (part.includes('@')) {
        const local = part.split('@')[0];
        return { name: local, email: part };
      }
      return { name: part, email: null };
    });
}
