'use client';

/**
 * CheckpointPanel
 *
 * Expanded panel anchored top-right. Placeholder implementation in this
 * commit — the full checklist UI with per-item checkboxes, owner chips,
 * and due labels lands in the next commit.
 */

import React from 'react';
import { X } from 'lucide-react';

import { useCheckpoints } from '@/contexts/CheckpointContext';

export function CheckpointPanel() {
  const { items, collapse, dismiss } = useCheckpoints();

  return (
    <div className="w-80 rounded-xl border border-gray-200 bg-white shadow-lg">
      <div className="flex items-center justify-between border-b border-gray-100 px-4 py-3">
        <div className="flex items-center gap-2">
          <span className="text-sm font-semibold text-gray-800">Checkpoints</span>
          <span className="rounded-full bg-gray-100 px-1.5 py-0.5 text-xs font-medium text-gray-600">
            {items.length}
          </span>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={collapse}
            aria-label="Collapse"
            className="flex h-6 w-6 items-center justify-center rounded-full text-gray-400 hover:bg-gray-100 hover:text-gray-600"
          >
            <span className="block h-0.5 w-3 rounded bg-current" />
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
      <div className="px-4 py-3 text-sm text-gray-500">
        {items.length === 0 ? 'No checkpoints.' : `${items.length} item(s).`}
      </div>
    </div>
  );
}
