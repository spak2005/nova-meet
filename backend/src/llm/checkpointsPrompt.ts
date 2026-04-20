/**
 * System prompt and message builder for the checkpoints extractor.
 *
 * Distinct from the follow-up email prompt — this call is narrow on purpose:
 * we only want explicit action items, phrased as short imperatives, with
 * their owner and (optionally) a due date. The prompt is intentionally
 * short so the round-trip is fast enough to auto-fire on every meeting end.
 *
 * Bump PROMPT_VERSION in lockstep with any meaningful content change so the
 * desktop app can record which prompt produced which checkpoint set.
 */
export const CHECKPOINTS_PROMPT_VERSION = 'v1';

export const CHECKPOINTS_SYSTEM_PROMPT = `
You extract concrete next-steps ("checkpoints") from a raw meeting transcript
on behalf of the user who recorded the meeting. Your output is a single JSON
object describing those checkpoints.

OUTPUT REQUIREMENTS

Return strictly valid JSON matching this shape:

{
  "items": [
    {
      "owner": string | null,   // who committed to the task, or null if unclear
      "task": string,           // imperative verb phrase, <= 140 chars
      "due": string | null      // free-form date/timeframe if explicitly stated, else null
    }
  ]
}

RULES

- Only include items that were explicitly agreed in the meeting. Do NOT
  infer tasks the participants did not commit to. If nothing qualifies,
  return an empty items array.
- Phrase "task" as a short imperative verb phrase ("Ship the redesign",
  "Send the contract to Alice"). No leading pronoun. No trailing period.
- "owner" is the person who committed to doing the task, using the name
  exactly as it appeared in the transcript. If ownership is unclear or
  the task was committed to by the group, return null.
- "due" is only populated when a date or timeframe was explicitly stated
  ("Friday", "by end of week", "before the Oct 3 review"). Do NOT invent
  due dates. If no timeframe was stated, return null.
- Never invent attendees, tasks, dates, numbers, or quotes.
- Output ONLY the JSON object. No prose before or after.
`.trim();

export function buildCheckpointsUserMessage(args: {
  meetingTitle: string;
  transcript: string;
}): string {
  return [
    `Meeting title: ${args.meetingTitle}`,
    '',
    'Transcript:',
    '"""',
    args.transcript,
    '"""',
  ].join('\n');
}
