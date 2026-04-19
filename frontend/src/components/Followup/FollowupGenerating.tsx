'use client';

/**
 * FollowupGenerating
 *
 * Generating-state body for the FollowupDialog. Shows a spinner alongside
 * a rotating phase message so the wait feels intentional rather than
 * laggy. The actual streamed token preview lands in A39.
 */

import { Loader2 } from 'lucide-react';
import { useEffect, useState } from 'react';

const PHASES = [
  'Reading the conversation…',
  'Picking out the key moments…',
  'Drafting your follow-up…',
  'Tightening the tone…',
];

const PHASE_INTERVAL_MS = 2200;

interface FollowupGeneratingProps {
  /** Live, token-by-token preview from the model. May be partial JSON. */
  preview?: string;
}

export function FollowupGenerating({ preview = '' }: FollowupGeneratingProps) {
  const [phaseIndex, setPhaseIndex] = useState(0);

  useEffect(() => {
    const id = window.setInterval(() => {
      setPhaseIndex((i) => (i + 1) % PHASES.length);
    }, PHASE_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, []);

  // The streamed payload is JSON, which would look like noise to the user.
  // Strip everything that isn't human-readable text so the preview reads
  // like a draft taking shape rather than raw model output.
  const previewText = humanizePreview(preview);

  return (
    <div className="flex flex-col items-center justify-center gap-4 py-8 text-sm text-muted-foreground">
      <Loader2 className="h-6 w-6 animate-spin text-primary" />
      <span aria-live="polite" className="transition-opacity">
        {PHASES[phaseIndex]}
      </span>
      {previewText && (
        <div className="mt-2 max-h-32 w-full overflow-hidden rounded-md bg-muted/40 px-3 py-2 text-[11px] leading-relaxed text-muted-foreground/80">
          <div className="line-clamp-6 whitespace-pre-wrap">{previewText}</div>
        </div>
      )}
    </div>
  );
}

function humanizePreview(raw: string): string {
  if (!raw) return '';
  // Pull out anything that looks like quoted string content; this is the
  // user-visible text the model is filling into the JSON schema fields.
  const matches = raw.match(/"((?:[^"\\]|\\.){4,})"/g);
  if (!matches || matches.length === 0) return '';
  return matches
    .map((m) => m.slice(1, -1).replace(/\\n/g, '\n').replace(/\\"/g, '"'))
    // Skip schema field names (subject, body_markdown, etc.) — they're short
    // and lowercase with underscores; the body content is much longer.
    .filter((s) => s.length > 8)
    .join(' ');
}
