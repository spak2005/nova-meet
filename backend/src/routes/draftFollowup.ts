import { Hono } from 'hono';
import { z } from 'zod';

import { draftFollowup } from '../llm/openai.js';
import { PROMPT_VERSION } from '../llm/prompt.js';
import { isMeaningful } from '../transcriptQuality.js';

/**
 * POST /v1/draft-followup
 *
 * Request body: { meetingId, title, transcript }
 * Response (200, drafted): { meetingId, promptVersion, draft: {...} }
 * Response (200, empty):   { meetingId, promptVersion, empty: true }
 * Response (400): { error: 'invalid_request', issues: [...] }
 * Response (502): { error: 'llm_failed', message: '...' }
 *
 * Synchronous, non-streaming. The model call typically takes a few seconds;
 * the desktop app shows its own animation during the wait.
 *
 * Empty short-circuit: if the transcript fails the pre-flight quality
 * check (silence / Whisper hallucinations / too short), we return
 * `200 { empty: true }` without calling OpenAI. Defense-in-depth — the
 * Rust desktop client already runs the same check before hitting us, so
 * this branch mostly protects against third-party callers with the
 * shared bearer token feeding in silent transcripts.
 */

const DraftFollowupRequest = z.object({
  meetingId: z.string().min(1, 'meetingId is required'),
  title: z.string().min(1, 'title is required'),
  transcript: z
    .string()
    .min(1, 'transcript is required')
    .max(500_000, 'transcript exceeds 500k character limit'),
});

export type DraftFollowupRequest = z.infer<typeof DraftFollowupRequest>;

export const draftFollowupRouter = new Hono();

draftFollowupRouter.post('/', async (c) => {
  const raw = await c.req.json().catch(() => null);
  const parsed = DraftFollowupRequest.safeParse(raw);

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
      promptVersion: PROMPT_VERSION,
      empty: true,
    });
  }

  try {
    const draft = await draftFollowup({
      meetingTitle: parsed.data.title,
      transcript: parsed.data.transcript,
    });

    return c.json({
      meetingId: parsed.data.meetingId,
      promptVersion: PROMPT_VERSION,
      draft,
    });
  } catch (err) {
    console.error('[draft-followup] llm call failed', err);
    return c.json(
      {
        error: 'llm_failed',
        message: err instanceof Error ? err.message : 'unknown error',
      },
      502,
    );
  }
});
