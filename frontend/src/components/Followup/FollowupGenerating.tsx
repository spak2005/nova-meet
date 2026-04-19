'use client';

/**
 * FollowupGenerating
 *
 * Generating-state body for the FollowupDialog. Shows a spinner alongside
 * a rotating phase message so the wait feels intentional rather than
 * laggy. The full draft replaces this view in one shot once the model
 * finishes — we don't stream partial content to the UI.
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

export function FollowupGenerating() {
  const [phaseIndex, setPhaseIndex] = useState(0);

  useEffect(() => {
    const id = window.setInterval(() => {
      setPhaseIndex((i) => (i + 1) % PHASES.length);
    }, PHASE_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, []);

  return (
    <div className="flex flex-col items-center justify-center gap-4 py-12 text-sm text-muted-foreground">
      <Loader2 className="h-6 w-6 animate-spin text-primary" />
      <span aria-live="polite" className="transition-opacity">
        {PHASES[phaseIndex]}
      </span>
    </div>
  );
}
