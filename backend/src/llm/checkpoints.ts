import {
  buildCheckpointsUserMessage,
  CHECKPOINTS_SYSTEM_PROMPT,
} from './checkpointsPrompt.js';
import {
  CHECKPOINTS_JSON_SCHEMA,
  type CheckpointsResult,
} from './checkpointsSchema.js';
import { getOpenAIClient } from './openai.js';

/**
 * Hardcoded for v0. Same model family as the follow-up draft; users do not
 * configure this and the desktop app has no awareness of it.
 */
export const CHECKPOINTS_MODEL = 'gpt-5.4-mini';

export interface GenerateCheckpointsArgs {
  meetingTitle: string;
  transcript: string;
}

/**
 * Blocking call. Returns the parsed CheckpointsResult when OpenAI completes.
 *
 * This call is deliberately narrower than draftFollowup(): the schema is
 * items-only, so output tokens stay small and the round-trip is fast enough
 * to auto-fire on every meeting stop.
 */
export async function generateCheckpoints(
  args: GenerateCheckpointsArgs,
): Promise<CheckpointsResult> {
  const openai = getOpenAIClient();

  const completion = await openai.chat.completions.create({
    model: CHECKPOINTS_MODEL,
    messages: [
      { role: 'system', content: CHECKPOINTS_SYSTEM_PROMPT },
      { role: 'user', content: buildCheckpointsUserMessage(args) },
    ],
    response_format: {
      type: 'json_schema',
      json_schema: CHECKPOINTS_JSON_SCHEMA,
    },
  });

  const raw = completion.choices[0]?.message?.content;
  if (!raw) {
    throw new Error('OpenAI returned an empty completion');
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (e) {
    throw new Error(
      `OpenAI returned non-JSON content despite json_schema response_format: ${String(e)}`,
    );
  }

  // Trust the structured-output contract: schema is strict and the model is
  // required to emit conforming JSON. We cast rather than re-validating to
  // keep the hot path small. If the contract ever drifts, the desktop client
  // will surface the deserialisation error.
  return parsed as CheckpointsResult;
}
