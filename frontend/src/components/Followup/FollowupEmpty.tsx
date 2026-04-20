'use client';

/**
 * FollowupEmpty
 *
 * Empty-state body for the FollowupDialog. Rendered when the meeting's
 * follow-up row lands in the `empty` terminal state — i.e. the Rust
 * pre-flight transcript-quality check rejected the transcript before any
 * LLM call was made (silence, Whisper hallucinations, music-only audio,
 * too short to have meaningful speech).
 *
 * Intentionally friendly and blameless: this isn't a failure, just an
 * empty recording. No retry button, because retrying the same empty
 * recording would produce the same outcome — the only thing the user can
 * do is record another meeting, and they know how.
 */

import { MicOff } from 'lucide-react';

export function FollowupEmpty() {
  return (
    <div className="flex flex-col items-center justify-center gap-3 py-8 text-center">
      <MicOff className="h-6 w-6 text-muted-foreground" />
      <p className="text-sm font-medium">
        The meeting was too short or too quiet — I didn&apos;t hear anything 😬
      </p>
      <p className="max-w-sm text-xs text-muted-foreground">
        Nothing to draft a follow-up from. Record a meeting with spoken content
        and I&apos;ll have a draft waiting for you.
      </p>
    </div>
  );
}
