//! Pre-flight heuristic for deciding whether a concatenated transcript is
//! meaningful enough to hand to the LLM.
//!
//! Why this exists: Whisper is famous for hallucinating filler on silent or
//! musical audio — `[BLANK_AUDIO]`, `[MUSIC]`, bare `you`, `Thanks for
//! watching!`, `Bye.`, etc. If the user records a meeting that was mostly
//! silence (forgot to unmute, recorded music, accidental short recording)
//! the concatenated transcript is one of those tokens. Passing that to the
//! follow-up / checkpoints prompt either produces garbage or trips OpenAI's
//! structured-output machinery and surfaces as a generic error in the UI.
//!
//! [`is_meaningful`] filters those cases out deterministically *before* the
//! network call, so the generator can flip the row to an `empty` state and
//! the UI can show a friendly "no speech was captured" message instead of
//! "we couldn't draft your follow-up".
//!
//! The heuristic is intentionally English-biased for the hallucination
//! blacklist (those strings are verbatim quirks of the Whisper model), but
//! the length / word-count gates are language-agnostic — a real meeting in
//! any language easily clears them.

use std::collections::HashSet;
use std::sync::LazyLock;

/// Minimum number of characters after stripping markers + whitespace.
/// Tuned to reject Whisper hallucinations while letting real short turns
/// through ("sounds good, ship it" is ~20 chars and must pass).
pub const MIN_CLEAN_CHARS: usize = 15;

/// Minimum number of distinct alphanumeric words after cleaning.
/// A real meeting has at least a handful of distinct words; "you you you"
/// collapses to one distinct word and is rejected.
pub const MIN_DISTINCT_WORDS: usize = 4;

/// Known Whisper hallucinations observed on silent / musical / noisy audio.
/// All entries are lowercased and stripped of surrounding punctuation /
/// whitespace before comparison (see [`normalize_for_blacklist`]).
///
/// Keep this list conservative — anything here is treated as "not a real
/// meeting" regardless of length. False positives here mean a user who
/// legitimately said only "thank you" in a 5-second recording won't get a
/// draft, which is an acceptable trade.
const HALLUCINATION_STRINGS: &[&str] = &[
    "",
    ".",
    "you",
    "thank you",
    "thanks",
    "thanks for watching",
    "thanks for watching!",
    "thank you for watching",
    "thank you for watching!",
    "thank you so much for watching",
    "bye",
    "bye.",
    "bye bye",
    "goodbye",
    "okay",
    "ok",
    "mm",
    "mm-hmm",
    "uh",
    "uh huh",
    "yeah",
];

static HALLUCINATION_SET: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| HALLUCINATION_STRINGS.iter().copied().collect());

/// Strip bracketed / parenthesized non-speech markers that Whisper emits
/// for silence, music, applause, etc. Matches `[...]`, `(...)`, `<...>`
/// (including nested-free single-level ranges) case-insensitively.
///
/// We strip rather than try to classify each marker: any markerless text
/// left over is what we actually judge against. If the entire transcript
/// was `[MUSIC]\n[BLANK_AUDIO]` the output is whitespace, which the
/// downstream length check rejects.
fn strip_non_speech_markers(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        // Pair each opener with its closer. We don't attempt nested matching
        // because Whisper never emits nested markers.
        let closer = match c {
            '[' => Some(b']'),
            '(' => Some(b')'),
            '<' => Some(b'>'),
            _ => None,
        };
        if let Some(close) = closer {
            if let Some(rel) = bytes[i + 1..].iter().position(|b| *b == close) {
                // Skip the whole [...] / (...) / <...> span.
                i += rel + 2;
                // Replace the elided span with a single space so adjacent
                // words don't get glued together ("hello[MUSIC]world" ->
                // "hello world").
                out.push(' ');
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Collapse runs of whitespace into single spaces and trim ends. Cheap,
/// allocation-light compared to a regex.
fn collapse_whitespace(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true; // trim leading
    for ch in input.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    // trim trailing
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Lowercase + trim outer punctuation so "You.", "you!", " YOU " all map
/// to the same blacklist key. We deliberately preserve inner punctuation
/// (e.g. "mm-hmm") because removing it would make "thanks, for watching"
/// collide with "thanks for watching", which is fine but also makes
/// "okay," and "okay." not collide with "okay" — we do want those to.
fn normalize_for_blacklist(cleaned: &str) -> String {
    cleaned
        .trim_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
        .to_lowercase()
}

/// Count distinct alphanumeric tokens in `cleaned`. Punctuation is
/// discarded for token splitting but case is preserved-then-lowered so
/// "Sounds good. Sounds great." counts as 3 distinct words.
fn distinct_word_count(cleaned: &str) -> usize {
    let mut seen: HashSet<String> = HashSet::new();
    let mut current = String::new();
    let mut push_current = |cur: &mut String, seen: &mut HashSet<String>| {
        if !cur.is_empty() {
            seen.insert(std::mem::take(cur));
        }
    };
    for ch in cleaned.chars() {
        if ch.is_alphanumeric() {
            for low in ch.to_lowercase() {
                current.push(low);
            }
        } else {
            push_current(&mut current, &mut seen);
        }
    }
    push_current(&mut current, &mut seen);
    seen.len()
}

/// Inspect `transcript` and decide whether it's worth sending to the LLM.
///
/// Returns `true` if the transcript looks like real speech, `false` if it's
/// silence, Whisper hallucinations, or otherwise too thin.
///
/// Rejection rules (any one triggers a `false`):
///   1. After stripping markers + collapsing whitespace, the transcript is
///      shorter than [`MIN_CLEAN_CHARS`].
///   2. It normalizes exactly to a string in [`HALLUCINATION_STRINGS`].
///   3. It has fewer than [`MIN_DISTINCT_WORDS`] distinct alphanumeric
///      words.
///
/// The thresholds are conservative: a real meeting with actual discussion
/// trivially clears all three. The cases this rejects are exactly the
/// "user forgot to talk / recorded silence / recorded music" situations
/// the product flow should short-circuit.
pub fn is_meaningful(transcript: &str) -> bool {
    let without_markers = strip_non_speech_markers(transcript);
    let cleaned = collapse_whitespace(&without_markers);

    if cleaned.chars().count() < MIN_CLEAN_CHARS {
        return false;
    }

    let normalized = normalize_for_blacklist(&cleaned);
    if HALLUCINATION_SET.contains(normalized.as_str()) {
        return false;
    }

    if distinct_word_count(&cleaned) < MIN_DISTINCT_WORDS {
        return false;
    }

    true
}
