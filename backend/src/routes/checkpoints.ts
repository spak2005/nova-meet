import { Hono } from 'hono';
import { z } from 'zod';

import { generateCheckpoints } from '../llm/checkpoints.js';
import { CHECKPOINTS_PROMPT_VERSION } from '../llm/checkpointsPrompt.js';
import { isMeaningful } from '../transcriptQuality.js';

/**
 * POST /v1/checkpoints
 *
 * Request body: { meetingId, title, transcript }
 * Response (200, items): { meetingId, promptVersion, items: [...] }
 * Response (200, empty): { meetingId, promptVersion, empty: true }
 * Response (400): { error: 'invalid_request', issues: [...] }
 * Response (502): { error: 'llm_failed', message: '...' }
 *
 * Synchronous, non-streaming. This call is deliberately cheap so the desktop
 * app can auto-fire it on every meeting stop without a user gesture.
 *
 * Empty short-circuit: if the transcript fails the pre-flight quality
 * check (silence / Whisper hallucinations / too short), we return
 * `200 { empty: true }` without calling OpenAI. Mirrors /v1/draft-followup.
 */

const CheckpointsRequest = z.object({
  meetingId: z.string().min(1, 'meetingId is required'),
  title: z.string().min(1, 'title is required'),
  transcript: z
    .string()
    .min(1, 'transcript is required')
    .max(500_000, 'transcript exceeds 500k character limit'),
});

export type CheckpointsRequest = z.infer<typeof CheckpointsRequest>;

export const checkpointsRouter = new Hono();

checkpointsRouter.post('/', async (c) => {
  const raw = await c.req.json().catch(() => null);
  const parsed = CheckpointsRequest.safeParse(raw);

  if (!parsed.success) {
    return c.json(
      {
        error: 'invalid_request',
        issues: parsed.error.issues.map((i) => ({
          path: i.path.join('.'),
          message: i.message,
        })),
      },
      400,
    );
  }

  if (!isMeaningful(parsed.data.transcript)) {
    return c.json({
      meetingId: parsed.data.meetingId,
      promptVersion: CHECKPOINTS_PROMPT_VERSION,
      empty: true,
    });
  }

  try {
    const result = await generateCheckpoints({
      meetingTitle: parsed.data.title,
      transcript: parsed.data.transcript,
    });

    return c.json({
      meetingId: parsed.data.meetingId,
      promptVersion: CHECKPOINTS_PROMPT_VERSION,
      items: result.items,
    });
  } catch (err) {
    console.error('[checkpoints] llm call failed', err);
    return c.json(
      {
        error: 'llm_failed',
        message: err instanceof Error ? err.message : 'unknown error',
      },
      502,
    );
  }
});
