'use client';

/**
 * CheckpointPanel
 *
 * Expanded panel anchored top-right. Shows the full checklist with:
 *   - collapse button to go back to the pill
 *   - dismiss button to hide the card entirely (persists dismissed_at)
 *   - per-item checkbox via <CheckpointItem />
 *   - completed items drop opacity but stay in place (no reordering) so
 *     the user sees their own progress rather than a shrinking list
 *
 * Renders state-specific bodies for generating / error / empty / ready.
 */

import React, { useMemo } from 'react';
import { ChevronUp, Loader2, MicOff, X } from 'lucide-react';

import { useCheckpoints } from '@/contexts/CheckpointContext';
import { CheckpointItem } from './CheckpointItem';

export function CheckpointPanel() {
  const { items, job, collapse, dismiss, toggleDone } = useCheckpoints();

  const status = job?.status ?? 'generating';

  const { remainingCount, totalCount } = useMemo(
    () => ({
      remainingCount: items.filter((i) => !i.done).length,
      totalCount: items.length,
    }),
    [items],
  );

  return (
    <div className="w-[360px] max-h-[70vh] overflow-hidden rounded-xl border border-gray-200 bg-white shadow-xl flex flex-col">
      {/* header */}
      <div className="flex items-center justify-between border-b border-gray-100 px-4 py-3">
        <div className="flex items-center gap-2">
          <span className="text-sm font-semibold text-gray-800">Checkpoints</span>
          {status === 'ready' && totalCount > 0 && (
            <span className="rounded-full bg-gray-100 px-1.5 py-0.5 text-xs font-medium text-gray-600">
              {remainingCount}/{totalCount}
            </span>
          )}
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={collapse}
            aria-label="Collapse"
            className="flex h-6 w-6 items-center justify-center rounded-full text-gray-400 hover:bg-gray-100 hover:text-gray-600"
          >
            <ChevronUp className="h-4 w-4" />
          </button>
          <button
            type="button"
            onClick={() => {
              dismiss().catch((err) => {
                console.error('[CheckpointPanel] dismiss failed', err);
              });
            }}
            aria-label="Dismiss checkpoints"
            className="flex h-6 w-6 items-center justify-center rounded-full text-gray-400 hover:bg-gray-100 hover:text-gray-600"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* body */}
      <div className="flex-1 overflow-y-auto px-2 py-2">
        {status === 'generating' && (
          <div className="flex items-center gap-2 px-2 py-6 text-sm text-gray-500">
            <Loader2 className="h-4 w-4 animate-spin" />
            <span>Pulling next-steps from the meeting…</span>
          </div>
        )}

        {status === 'error' && (
          <div className="px-2 py-4 text-sm text-gray-600">
            <p className="font-medium text-red-600">Could not generate checkpoints.</p>
            {job?.errorMessage && (
              <p className="mt-1 text-xs text-gray-500">{job.errorMessage}</p>
            )}
          </div>
        )}

        {/*
          `empty` is distinct from `error`: the Rust pre-flight rejected
          the transcript as non-meaningful (silence / Whisper
          hallucinations / music only). We never called the LLM, so it's
          not a failure — it's just nothing to pull out. Matches the tone
          of FollowupEmpty.
        */}
        {status === 'empty' && (
          <div className="flex flex-col items-center gap-2 px-2 py-6 text-center text-sm text-gray-600">
            <MicOff className="h-5 w-5 text-gray-400" />
            <p className="font-medium text-gray-700">
              Nothing to pull out 😬
            </p>
            <p className="max-w-[280px] text-xs text-gray-500">
              The meeting was too short or too quiet for me to spot any
              next-steps.
            </p>
          </div>
        )}

        {status === 'ready' && items.length === 0 && (
          <div className="px-2 py-6 text-sm text-gray-500">
            No concrete next-steps were agreed in this meeting.
          </div>
        )}

        {status === 'ready' && items.length > 0 && (
          <ul className="flex flex-col">
            {items.map((item) => (
              <CheckpointItem
                key={item.id}
                item={item}
                onToggle={(id, done) => {
                  toggleDone(id, done).catch((err) => {
                    console.error('[CheckpointPanel] toggle failed', err);
                  });
                }}
              />
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
