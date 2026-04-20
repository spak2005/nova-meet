/**
 * Checkpoint Service
 *
 * Thin 1:1 wrapper around the Tauri commands defined in
 * `frontend/src-tauri/src/checkpoints/commands.rs`. Keeps invoke() argument
 * names + return shapes typed and out of UI components.
 *
 * Mirrors the shape of `followupService.ts` for parity.
 */

import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';

/**
 * All terminal + in-flight states for a checkpoint job row.
 *
 * `empty` is a terminal state that means the Rust pre-flight transcript-
 * quality check rejected the transcript (silence, Whisper hallucinations,
 * etc.) and no LLM call was made. The card renders a friendly
 * "nothing to pull out" body in this state, not an error body.
 */
export type CheckpointJobStatus =
  | 'generating'
  | 'ready'
  | 'error'
  | 'empty';

export interface CheckpointJobView {
  id: string;
  meetingId: string;
  status: CheckpointJobStatus;
  errorMessage: string | null;
  promptVersion: string | null;
  model: string | null;
  dismissedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface CheckpointView {
  id: string;
  meetingId: string;
  owner: string | null;
  task: string;
  due: string | null;
  done: boolean;
  orderIndex: number;
  createdAt: string;
}

class CheckpointService {
  /**
   * Kick off checkpoint extraction for a meeting. Returns the new (or
   * replaced) job id immediately. Subscribe to the events below to react
   * to progress / completion / failure.
   */
  async generate(meetingId: string): Promise<string> {
    return invoke<string>('generate_checkpoints', { meetingId });
  }

  /**
   * Load the current job row for a meeting. `null` if no generation has
   * ever been started for it.
   */
  async getJob(meetingId: string): Promise<CheckpointJobView | null> {
    return invoke<CheckpointJobView | null>('get_checkpoint_job', { meetingId });
  }

  /**
   * List the checkpoint items for a meeting in emitted order.
   */
  async list(meetingId: string): Promise<CheckpointView[]> {
    return invoke<CheckpointView[]>('list_checkpoints', { meetingId });
  }

  /**
   * Flip the done flag for a single checkpoint. Idempotent.
   */
  async toggleDone(checkpointId: string, done: boolean): Promise<boolean> {
    return invoke<boolean>('toggle_checkpoint_done', {
      checkpointId,
      done,
    });
  }

  /**
   * Stamp dismissed_at so the card stops re-appearing. Idempotent.
   */
  async dismiss(meetingId: string): Promise<boolean> {
    return invoke<boolean>('dismiss_checkpoints', { meetingId });
  }

  // ----- event listeners -------------------------------------------------
  //
  // Event names mirror the constants in `checkpoints/generator.rs`. Each
  // listener returns an unlisten fn the caller MUST invoke on cleanup
  // (typically inside a useEffect's return).

  async onGenerating(
    callback: (payload: CheckpointsGeneratingEvent) => void,
  ): Promise<UnlistenFn> {
    return listen<CheckpointsGeneratingEvent>('checkpoints-generating', (event) => {
      callback(event.payload);
    });
  }

  async onReady(
    callback: (payload: CheckpointsReadyEvent) => void,
  ): Promise<UnlistenFn> {
    return listen<CheckpointsReadyEvent>('checkpoints-ready', (event) => {
      callback(event.payload);
    });
  }

  async onError(
    callback: (payload: CheckpointsErrorEvent) => void,
  ): Promise<UnlistenFn> {
    return listen<CheckpointsErrorEvent>('checkpoints-error', (event) => {
      callback(event.payload);
    });
  }

  /**
   * Subscribe to `checkpoints-empty`. Emitted when the Rust generator's
   * pre-flight transcript-quality check rejected the transcript, so no
   * LLM call was made and no items will arrive.
   */
  async onEmpty(
    callback: (payload: CheckpointsEmptyEvent) => void,
  ): Promise<UnlistenFn> {
    return listen<CheckpointsEmptyEvent>('checkpoints-empty', (event) => {
      callback(event.payload);
    });
  }
}

export interface CheckpointsGeneratingEvent {
  meetingId: string;
  jobId: string;
}

export interface CheckpointsReadyEvent {
  meetingId: string;
  jobId: string;
  count: number;
}

export interface CheckpointsErrorEvent {
  meetingId: string;
  jobId: string;
  message: string;
}

/**
 * Payload mirror of `checkpoints-empty`. Minimal: the card just needs to
 * know which job flipped to empty to refresh its view.
 */
export interface CheckpointsEmptyEvent {
  meetingId: string;
  jobId: string;
}

export const checkpointService = new CheckpointService();
