'use client';

/**
 * CheckpointItem
 *
 * A single row in the expanded CheckpointPanel. Built without a Radix
 * checkbox primitive (not present in our ui/) — uses lucide icons against
 * a plain <button> so the interaction feels native without adding a dep.
 */

import React from 'react';
import { CheckSquare, Square } from 'lucide-react';

import type { CheckpointView } from '@/services/checkpointService';

interface CheckpointItemProps {
  item: CheckpointView;
  onToggle: (id: string, done: boolean) => void;
}

export function CheckpointItem({ item, onToggle }: CheckpointItemProps) {
  const Icon = item.done ? CheckSquare : Square;

  return (
    <li
      className={`group flex items-start gap-2 rounded-md px-2 py-1.5 transition-opacity ${
        item.done ? 'opacity-50' : 'opacity-100'
      }`}
    >
      <button
        type="button"
        onClick={() => onToggle(item.id, !item.done)}
        aria-label={item.done ? 'Mark as not done' : 'Mark as done'}
        aria-pressed={item.done}
        className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded text-gray-500 hover:text-gray-900"
      >
        <Icon className="h-4 w-4" />
      </button>

      <div className="flex min-w-0 flex-col gap-1">
        <span
          className={`text-sm leading-snug text-gray-800 ${
            item.done ? 'line-through decoration-gray-400' : ''
          }`}
        >
          {item.task}
        </span>

        {(item.owner || item.due) && (
          <div className="flex flex-wrap items-center gap-1.5">
            {item.owner && (
              <span className="rounded-full bg-gray-100 px-2 py-0.5 text-xs font-medium text-gray-700">
                {item.owner}
              </span>
            )}
            {item.due && (
              <span className="rounded-full bg-amber-50 px-2 py-0.5 text-xs font-medium text-amber-800">
                {item.due}
              </span>
            )}
          </div>
        )}
      </div>
    </li>
  );
}
