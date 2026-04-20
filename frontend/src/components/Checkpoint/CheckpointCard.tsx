'use client';

/**
 * CheckpointCard
 *
 * Collapsed pill anchored top-right of the window. Shows:
 *   - generating: small spinner + "Checkpoints"
 *   - ready:      "Checkpoints" + count badge; clickable to expand
 *   - error:      "Checkpoints" + subtle error dot; clickable to expand
 *
 * Dismissal via the X button flips `dismissed_at` in the DB so the card
 * won't re-appear for this meeting.
 *
 * Slides in from the right with framer-motion when `isVisible` flips true;
 * slides out on dismiss. Expanding swaps the pill for the full panel
 * (sibling <CheckpointPanel />).
 */

import React from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Loader2, X } from 'lucide-react';

import { useCheckpoints } from '@/contexts/CheckpointContext';
import { CheckpointPanel } from './CheckpointPanel';

export function CheckpointCard() {
  const { isVisible, isExpanded, job, items, expand, dismiss } = useCheckpoints();

  if (!isVisible) return null;

  // If dismissed on the server (reopened past meeting case), honor that by
  // not rendering.
  if (job?.dismissedAt) return null;

  const status = job?.status ?? 'generating';
  const remaining = items.filter((i) => !i.done).length;

  const handleDismiss = (e: React.MouseEvent) => {
    e.stopPropagation();
    dismiss().catch((err) => {
      console.error('[CheckpointCard] dismiss failed', err);
    });
  };

  const handleClick = () => {
    if (status === 'generating') return;
    expand();
  };

  return (
    <div className="fixed top-4 right-4 z-50">
      <AnimatePresence mode="wait">
        {isExpanded ? (
          <motion.div
            key="panel"
            initial={{ opacity: 0, y: -8, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -8, scale: 0.98 }}
            transition={{ duration: 0.18, ease: 'easeOut' }}
          >
            <CheckpointPanel />
          </motion.div>
        ) : (
          <motion.button
            key="pill"
            type="button"
            onClick={handleClick}
            initial={{ opacity: 0, x: 24 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: 24 }}
            transition={{ duration: 0.22, ease: 'easeOut' }}
            className={`flex items-center gap-2 rounded-full border border-gray-200 bg-white px-3 py-2 text-sm shadow-md transition-colors ${
              status === 'generating'
                ? 'cursor-default'
                : 'hover:border-gray-300 hover:shadow-lg'
            }`}
          >
            {status === 'generating' && (
              <Loader2 className="h-3.5 w-3.5 animate-spin text-gray-500" />
            )}
            {status === 'error' && (
              <span className="inline-block h-2 w-2 rounded-full bg-red-500" aria-hidden />
            )}
            {/*
              Empty state uses a neutral grey dot, distinct from the red
              error dot. It's a "nothing happened" signal, not a "something
              broke" signal — visual styling should reflect that.
            */}
            {status === 'empty' && (
              <span className="inline-block h-2 w-2 rounded-full bg-gray-300" aria-hidden />
            )}
            <span className="font-medium text-gray-800">Checkpoints</span>
            {status === 'ready' && items.length > 0 && (
              <span className="ml-0.5 rounded-full bg-gray-100 px-1.5 py-0.5 text-xs font-medium text-gray-600">
                {remaining}
              </span>
            )}
            <span
              role="button"
              tabIndex={0}
              onClick={handleDismiss}
              onKeyDown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  handleDismiss(e as unknown as React.MouseEvent);
                }
              }}
              aria-label="Dismiss checkpoints"
              className="ml-1 flex h-5 w-5 items-center justify-center rounded-full text-gray-400 hover:bg-gray-100 hover:text-gray-600"
            >
              <X className="h-3.5 w-3.5" />
            </span>
          </motion.button>
        )}
      </AnimatePresence>
    </div>
  );
}
