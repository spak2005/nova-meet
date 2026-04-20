/**
 * Pre-flight heuristic mirroring the Rust `transcript_quality` module in
 * `frontend/src-tauri/src/transcript_quality.rs`.
 *
 * Defense-in-depth: the desktop app already runs this check in Rust before
 * calling the proxy, so this backend mirror is effectively a no-op for
 * traffic from the official desktop client. The reason it exists anyway is
 * that `/v1/draft-followup` and `/v1/checkpoints` are publicly reachable
 * (shared-bearer auth only), so any third-party caller with the token
 * could still feed us a silent-meeting transcript and waste the OpenAI
 * spending cap. Short-circuiting here keeps the cap from being drained
 * on obviously-empty input regardless of caller.
 *
 * Thresholds + hallucination list MUST match the Rust side. If you change
 * one, change the other. The tests in
 * `frontend/src-tauri/src/transcript_quality.rs` are the source of truth
 * for behavior parity.
 */

/** Minimum characters after stripping markers + whitespace. */
export const MIN_CLEAN_CHARS = 15;

/** Minimum distinct alphanumeric words after cleaning. */
export const MIN_DISTINCT_WORDS = 4;

/**
 * Known Whisper hallucinations on silent / musical / noisy audio.
 * Keep in sync with HALLUCINATION_STRINGS in the Rust module.
 */
const HALLUCINATION_STRINGS: readonly string[] = [
  '',
  '.',
  'you',
  'thank you',
  'thanks',
  'thanks for watching',
  'thanks for watching!',
  'thank you for watching',
  'thank you for watching!',
  'thank you so much for watching',
  'bye',
  'bye.',
  'bye bye',
  'goodbye',
  'okay',
  'ok',
  'mm',
  'mm-hmm',
  'uh',
  'uh huh',
  'yeah',
];

const HALLUCINATION_SET: ReadonlySet<string> = new Set(HALLUCINATION_STRINGS);

/**
 * Strip `[...]`, `(...)`, `<...>` spans (replacing each with a single space
 * so adjacent words don't glue together). Matches the Rust helper. No
 * nested-matching — Whisper never emits nested markers.
 */
function stripNonSpeechMarkers(input: string): string {
  let out = '';
  let i = 0;
  while (i < input.length) {
    const ch = input[i];
    const closer =
      ch === '[' ? ']' : ch === '(' ? ')' : ch === '<' ? '>' : null;
    if (closer !== null) {
      const closeIdx = input.indexOf(closer, i + 1);
      if (closeIdx !== -1) {
        out += ' ';
        i = closeIdx + 1;
        continue;
      }
    }
    out += ch;
    i += 1;
  }
  return out;
}

/** Collapse runs of whitespace into single spaces and trim the ends. */
function collapseWhitespace(input: string): string {
  return input.replace(/\s+/g, ' ').trim();
}

/** Lowercase + strip surrounding punctuation/whitespace for blacklist lookup. */
function normalizeForBlacklist(cleaned: string): string {
  return cleaned
    .replace(/^[\s\p{P}]+|[\s\p{P}]+$/gu, '')
    .toLowerCase();
}

/** Count distinct alphanumeric tokens (case-insensitive). */
function distinctWordCount(cleaned: string): number {
  const seen = new Set<string>();
  const matches = cleaned.toLowerCase().match(/[\p{L}\p{N}]+/gu);
  if (!matches) return 0;
  for (const w of matches) seen.add(w);
  return seen.size;
}

/**
 * Decide whether `transcript` is worth sending to the LLM.
 *
 * Returns `false` if the transcript is silent / filler / below threshold,
 * `true` otherwise. Rejection rules (any triggers false):
 *   1. After stripping markers + collapsing whitespace, < MIN_CLEAN_CHARS.
 *   2. Normalizes to a string in HALLUCINATION_STRINGS.
 *   3. Fewer than MIN_DISTINCT_WORDS distinct alphanumeric words.
 */
export function isMeaningful(transcript: string): boolean {
  const cleaned = collapseWhitespace(stripNonSpeechMarkers(transcript));

  if ([...cleaned].length < MIN_CLEAN_CHARS) {
    return false;
  }

  if (HALLUCINATION_SET.has(normalizeForBlacklist(cleaned))) {
    return false;
  }

  if (distinctWordCount(cleaned) < MIN_DISTINCT_WORDS) {
    return false;
  }

  return true;
}
