/**
 * Wire shape for the follow-up draft returned to the desktop app.
 *
 * The TypeScript type is the source of truth on this side. The JSON Schema
 * below mirrors it and is passed to OpenAI's structured-output mode so the
 * model is constrained to emit exactly this shape.
 *
 * KEEP THE TWO IN SYNC. If you add a field to FollowupDraft, add it to
 * FOLLOWUP_DRAFT_JSON_SCHEMA in the same commit.
 */

export interface FollowupRecipient {
  name: string;
  email: string | null;
}

export interface FollowupActionItem {
  owner: string | null;
  task: string;
  due: string | null;
}

export interface FollowupDraft {
  subject: string;
  recipients: FollowupRecipient[];
  body_markdown: string;
  action_items: FollowupActionItem[];
}

/**
 * JSON Schema for OpenAI's `response_format: { type: 'json_schema', ... }`.
 * Uses `strict: true` and `additionalProperties: false` everywhere so the
 * model cannot drift the shape.
 */
export const FOLLOWUP_DRAFT_JSON_SCHEMA = {
  name: 'followup_draft',
  strict: true,
  schema: {
    type: 'object',
    additionalProperties: false,
    required: ['subject', 'recipients', 'body_markdown', 'action_items'],
    properties: {
      subject: {
        type: 'string',
        description: 'Email subject line. Should be <= 80 characters.',
      },
      recipients: {
        type: 'array',
        description:
          'Participants identified from the transcript, excluding the user. Empty array if none can be identified.',
        items: {
          type: 'object',
          additionalProperties: false,
          required: ['name', 'email'],
          properties: {
            name: { type: 'string' },
            email: { type: ['string', 'null'] },
          },
        },
      },
      body_markdown: {
        type: 'string',
        description:
          'The email body in plain markdown. No salutation tied to a specific name; no signature.',
      },
      action_items: {
        type: 'array',
        description:
          'Action items explicitly agreed in the meeting. Empty array if none.',
        items: {
          type: 'object',
          additionalProperties: false,
          required: ['owner', 'task', 'due'],
          properties: {
            owner: { type: ['string', 'null'] },
            task: { type: 'string' },
            due: { type: ['string', 'null'] },
          },
        },
      },
    },
  },
} as const;
