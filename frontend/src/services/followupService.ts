/**
 * Follow-up Service
 *
 * Thin 1:1 wrapper around the Tauri commands defined in
 * `frontend/src-tauri/src/followup/commands.rs`. Keeps invoke() argument
 * names + return shapes typed and out of UI components.
 *
 * Event listeners land in A30 (in this same file).
 */

import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';

export interface FollowupRecipient {
  name: string;
  email: string | null;
}

export interface FollowupActionItem {
  owner: string | null;
  task: string;
  due: string | null;
}

export type FollowupStatus = 'generating' | 'ready' | 'error' | 'sent';

export interface FollowupView {
  id: string;
  meetingId: string;
  status: FollowupStatus;
  subject: string | null;
  recipients: FollowupRecipient[];
  bodyMarkdown: string | null;
  actionItems: FollowupActionItem[];
  errorMessage: string | null;
  promptVersion: string | null;
  model: string | null;
  createdAt: string;
  updatedAt: string;
  sentAt: string | null;
}

class FollowupService {
  /**
   * Kick off generation for a meeting. Returns the new (or replaced)
   * `meeting_followups.id` immediately. Subscribe to the events below to
   * react to progress / completion / failure.
   */
  async generate(meetingId: string): Promise<string> {
    return invoke<string>('generate_followup', { meetingId });
  }

  /**
   * Look up the current follow-up for a meeting. `null` if no generation
   * has ever been started for it.
   */
  async get(meetingId: string): Promise<FollowupView | null> {
    return invoke<FollowupView | null>('get_followup', { meetingId });
  }

  /**
   * Persist user edits. Should be called debounced from the dialog (~500ms).
   */
  async update(args: {
    followupId: string;
    subject: string;
    recipients: FollowupRecipient[];
    bodyMarkdown: string;
  }): Promise<boolean> {
    return invoke<boolean>('update_followup', {
      followupId: args.followupId,
      subject: args.subject,
      recipients: args.recipients,
      bodyMarkdown: args.bodyMarkdown,
    });
  }

  /**
   * Flip the follow-up to `sent`. Idempotent.
   */
  async markSent(followupId: string): Promise<boolean> {
    return invoke<boolean>('mark_followup_sent', { followupId });
  }

  // ----- event listeners -------------------------------------------------
  //
  // Event names mirror the constants in `followup/generator.rs`. Each
  // listener returns an unlisten fn the caller MUST invoke on cleanup
  // (typically inside a useEffect's return).

  async onGenerating(
    callback: (payload: FollowupGeneratingEvent) => void,
  ): Promise<UnlistenFn> {
    return listen<FollowupGeneratingEvent>('followup-generating', (event) => {
      callback(event.payload);
    });
  }

  async onProgress(
    callback: (payload: FollowupProgressEvent) => void,
  ): Promise<UnlistenFn> {
    return listen<FollowupProgressEvent>('followup-progress', (event) => {
      callback(event.payload);
    });
  }

  async onReady(
    callback: (payload: FollowupReadyEvent) => void,
  ): Promise<UnlistenFn> {
    return listen<FollowupReadyEvent>('followup-ready', (event) => {
      callback(event.payload);
    });
  }

  async onError(
    callback: (payload: FollowupErrorEvent) => void,
  ): Promise<UnlistenFn> {
    return listen<FollowupErrorEvent>('followup-error', (event) => {
      callback(event.payload);
    });
  }
}

export interface FollowupGeneratingEvent {
  meetingId: string;
  followupId: string;
}

export interface FollowupProgressEvent {
  meetingId: string;
  followupId: string;
  delta: string;
}

export interface FollowupReadyEvent {
  meetingId: string;
  followupId: string;
}

export interface FollowupErrorEvent {
  meetingId: string;
  followupId: string;
  message: string;
}

export const followupService = new FollowupService();
