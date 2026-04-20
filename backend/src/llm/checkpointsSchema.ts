/**
 * Wire shape for the checkpoints extraction returned to the desktop app.
 *
 * The TypeScript type is the source of truth on this side. The JSON Schema
 * below mirrors it and is passed to OpenAI's structured-output mode so the
 * model is constrained to emit exactly this shape.
 *
 * KEEP THE TWO IN SYNC. If you add a field to CheckpointItem, add it to
 * CHECKPOINTS_JSON_SCHEMA in the same commit.
 */

export interface CheckpointItem {
  owner: string | null;
  task: string;
  due: string | null;
}

export interface CheckpointsResult {
  items: CheckpointItem[];
}

/**
 * JSON Schema for OpenAI's `response_format: { type: 'json_schema', ... }`.
 * Uses `strict: true` and `additionalProperties: false` everywhere so the
 * model cannot drift the shape.
 */
export const CHECKPOINTS_JSON_SCHEMA = {
  name: 'checkpoints_result',
  strict: true,
  schema: {
    type: 'object',
    additionalProperties: false,
    required: ['items'],
    properties: {
      items: {
        type: 'array',
        description:
          'Explicit next-steps agreed in the meeting. Empty array if none.',
        items: {
          type: 'object',
          additionalProperties: false,
          required: ['owner', 'task', 'due'],
          properties: {
            owner: { type: ['string', 'null'] },
            task: {
              type: 'string',
              description: 'Imperative verb phrase, <= 140 characters.',
            },
            due: { type: ['string', 'null'] },
          },
        },
      },
    },
  },
} as const;
