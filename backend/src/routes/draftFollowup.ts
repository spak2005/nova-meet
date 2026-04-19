import { Hono } from 'hono';
import { streamSSE } from 'hono/streaming';
import { z } from 'zod';

import { streamFollowup } from '../llm/openai.js';
import { PROMPT_VERSION } from '../llm/prompt.js';

/**
 * POST /v1/draft-followup
 *
 * Request body: { meetingId, title, transcript }
 * Response: Server-Sent Events stream.
 *   - event: token   data: { "delta": "..." }     (zero or more)
 *   - event: done    data: { "meetingId", "promptVersion", "draft": {...} }
 *   - event: error   data: { "message": "..." }   (on failure)
 *
 * Validation errors still return synchronous JSON 400s before the stream opens.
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

  return streamSSE(c, async (stream) => {
    try {
      const gen = streamFollowup({
        meetingTitle: parsed.data.title,
        transcript: parsed.data.transcript,
      });

      while (true) {
        const next = await gen.next();
        if (next.done) {
          await stream.writeSSE({
            event: 'done',
            data: JSON.stringify({
              meetingId: parsed.data.meetingId,
              promptVersion: PROMPT_VERSION,
              draft: next.value,
            }),
          });
          return;
        }
        await stream.writeSSE({
          event: 'token',
          data: JSON.stringify(next.value),
        });
      }
    } catch (err) {
      console.error('[draft-followup] streaming failed', err);
      await stream.writeSSE({
        event: 'error',
        data: JSON.stringify({
          message: err instanceof Error ? err.message : 'unknown error',
        }),
      });
    }
  });
});
