import OpenAI from 'openai';

import { config } from '../config.js';
import { buildUserMessage, SYSTEM_PROMPT } from './prompt.js';
import { FOLLOWUP_DRAFT_JSON_SCHEMA, type FollowupDraft } from './schema.js';

/**
 * Hardcoded for v0. The whole product is opinionated about which model to use;
 * users do not configure this and the desktop app has no awareness of it.
 */
export const FOLLOWUP_MODEL = 'gpt-5.4-mini';

/**
 * Singleton OpenAI client. Constructed lazily so importing this module does
 * not throw if the API key is unset (config.ts already guards for that on
 * server boot, but tests may import this without booting the server).
 */
let client: OpenAI | null = null;

export function getOpenAIClient(): OpenAI {
  if (!client) {
    client = new OpenAI({ apiKey: config.openaiApiKey });
  }
  return client;
}

export interface DraftFollowupArgs {
  meetingTitle: string;
  transcript: string;
}

/**
 * Non-streaming, blocking call. Returns the parsed FollowupDraft.
 * Kept around for tests and as a fallback; the production route uses
 * streamFollowup below for time-to-first-token.
 */
export async function draftFollowup(args: DraftFollowupArgs): Promise<FollowupDraft> {
  const openai = getOpenAIClient();

  const completion = await openai.chat.completions.create({
    model: FOLLOWUP_MODEL,
    messages: [
      { role: 'system', content: SYSTEM_PROMPT },
      { role: 'user', content: buildUserMessage(args) },
    ],
    response_format: {
      type: 'json_schema',
      json_schema: FOLLOWUP_DRAFT_JSON_SCHEMA,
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

  // Trust the structured-output contract: the schema is strict and the model
  // is required to emit conforming JSON. We cast rather than re-validating to
  // keep the hot path small. If the contract ever drifts, the desktop client
  // will surface the deserialisation error.
  return parsed as FollowupDraft;
}

/**
 * Streaming variant. Yields partial-content deltas as they arrive from
 * OpenAI, then returns the fully parsed FollowupDraft once the stream
 * completes. Callers can forward each delta to clients (e.g. via SSE) so
 * the UI can show progress, then deliver the final structured draft.
 */
export async function* streamFollowup(
  args: DraftFollowupArgs,
): AsyncGenerator<{ delta: string }, FollowupDraft, void> {
  const openai = getOpenAIClient();

  const stream = await openai.chat.completions.create({
    model: FOLLOWUP_MODEL,
    stream: true,
    messages: [
      { role: 'system', content: SYSTEM_PROMPT },
      { role: 'user', content: buildUserMessage(args) },
    ],
    response_format: {
      type: 'json_schema',
      json_schema: FOLLOWUP_DRAFT_JSON_SCHEMA,
    },
  });

  let accumulated = '';
  for await (const chunk of stream) {
    const delta = chunk.choices[0]?.delta?.content ?? '';
    if (delta) {
      accumulated += delta;
      yield { delta };
    }
  }

  if (!accumulated) {
    throw new Error('OpenAI streaming completion produced no content');
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(accumulated);
  } catch (e) {
    throw new Error(
      `OpenAI streaming completion ended with non-JSON content: ${String(e)}`,
    );
  }

  return parsed as FollowupDraft;
}
