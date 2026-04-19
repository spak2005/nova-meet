'use client';

/**
 * FollowupError
 *
 * Error-state body for the FollowupDialog. Surfaces the failure message
 * from the Rust generator (network error, OpenAI error, transcript empty,
 * etc.) and offers a single retry action that re-runs generation for the
 * same meeting.
 */

import { AlertTriangle, RefreshCw } from 'lucide-react';

import { Button } from '@/components/ui/button';

interface FollowupErrorProps {
  message: string | null;
  onRetry: () => void;
}

export function FollowupError({ message, onRetry }: FollowupErrorProps) {
  return (
    <div className="flex flex-col items-center justify-center gap-3 py-8 text-center">
      <AlertTriangle className="h-6 w-6 text-destructive" />
      <p className="text-sm font-medium">We couldn't draft your follow-up.</p>
      {message && (
        <p className="max-w-sm text-xs text-muted-foreground break-words">{message}</p>
      )}
      <Button onClick={onRetry} variant="outline" size="sm" className="mt-2">
        <RefreshCw className="mr-1.5 h-3.5 w-3.5" />
        Try again
      </Button>
    </div>
  );
}
