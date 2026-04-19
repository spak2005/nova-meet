import { Hono } from 'hono';
import { z } from 'zod';

/**
 * POST /v1/draft-followup
 *
 * Request body: { meetingId, title, transcript }
 * Response (B14): echoes back a validated payload so we can confirm the
 * shape over the wire. The actual OpenAI call lands in B15 and SSE
 * streaming lands in B16.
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

  return c.json(
    {
      status: 'not_implemented',
      message: 'Validation succeeded; OpenAI call lands in B15.',
      received: {
        meetingId: parsed.data.meetingId,
        title: parsed.data.title,
        transcriptChars: parsed.data.transcript.length,
      },
    },
    501,
  );
});
