'use client';

/**
 * FollowupContext
 *
 * App-wide state + actions for the post-meeting follow-up dialog.
 *
 * Shape only in A31; actions + listener wiring land in A32.
 */

import React, { createContext, useContext, useMemo, useState } from 'react';

import type { FollowupView } from '@/services/followupService';

interface FollowupContextValue {
  /** Whether the follow-up dialog is currently open. */
  isOpen: boolean;
  /** The meeting whose follow-up is currently being shown / generated. */
  activeMeetingId: string | null;
  /** The latest persisted follow-up row for `activeMeetingId`, if loaded. */
  followup: FollowupView | null;
  /** Streaming token deltas accumulated while the model is generating. */
  generatingPreview: string;
  /** Last error message from a failed generation, if any. */
  errorMessage: string | null;

  // Actions are placeholders in A31; A32 wires them up to followupService.
  open: (meetingId: string) => void;
  close: () => void;
}

const FollowupContext = createContext<FollowupContextValue | undefined>(undefined);

export function FollowupProvider({ children }: { children: React.ReactNode }) {
  const [isOpen, setIsOpen] = useState(false);
  const [activeMeetingId, setActiveMeetingId] = useState<string | null>(null);
  const [followup] = useState<FollowupView | null>(null);
  const [generatingPreview] = useState<string>('');
  const [errorMessage] = useState<string | null>(null);

  const value = useMemo<FollowupContextValue>(
    () => ({
      isOpen,
      activeMeetingId,
      followup,
      generatingPreview,
      errorMessage,
      open: (meetingId: string) => {
        setActiveMeetingId(meetingId);
        setIsOpen(true);
      },
      close: () => {
        setIsOpen(false);
      },
    }),
    [isOpen, activeMeetingId, followup, generatingPreview, errorMessage],
  );

  return <FollowupContext.Provider value={value}>{children}</FollowupContext.Provider>;
}

export function useFollowup(): FollowupContextValue {
  const ctx = useContext(FollowupContext);
  if (!ctx) {
    throw new Error('useFollowup must be used within a FollowupProvider');
  }
  return ctx;
}
