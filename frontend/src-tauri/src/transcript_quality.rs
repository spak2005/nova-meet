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
    let push_current = |cur: &mut String, seen: &mut HashSet<String>| {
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

#[cfg(test)]
mod tests {
    use super::*;

    // ---- rejects: silence / non-speech markers ---------------------------

    #[test]
    fn rejects_empty() {
        assert!(!is_meaningful(""));
    }

    #[test]
    fn rejects_whitespace_only() {
        assert!(!is_meaningful("   \n\t  \n"));
    }

    #[test]
    fn rejects_blank_audio_marker() {
        assert!(!is_meaningful("[BLANK_AUDIO]"));
    }

    #[test]
    fn rejects_music_marker() {
        assert!(!is_meaningful("[MUSIC]"));
    }

    #[test]
    fn rejects_lowercase_music_marker() {
        assert!(!is_meaningful("[music playing]"));
    }

    #[test]
    fn rejects_parenthesized_music() {
        assert!(!is_meaningful("(music)"));
    }

    #[test]
    fn rejects_mixed_silence_markers() {
        assert!(!is_meaningful(
            "[BLANK_AUDIO]\n[Silence]\n(music playing)\n<inaudible>"
        ));
    }

    // ---- rejects: known Whisper hallucinations on silent audio ----------

    #[test]
    fn rejects_bare_you() {
        assert!(!is_meaningful("you"));
    }

    #[test]
    fn rejects_bare_you_with_punctuation() {
        assert!(!is_meaningful("You."));
    }

    #[test]
    fn rejects_thanks_for_watching() {
        assert!(!is_meaningful("Thanks for watching!"));
    }

    #[test]
    fn rejects_thank_you() {
        assert!(!is_meaningful("Thank you."));
    }

    #[test]
    fn rejects_bye() {
        assert!(!is_meaningful("Bye."));
    }

    // ---- rejects: thin content below thresholds -------------------------

    #[test]
    fn rejects_single_short_word() {
        assert!(!is_meaningful("hi"));
    }

    #[test]
    fn rejects_under_min_chars_after_stripping() {
        // "[MUSIC] hello" -> " hello" -> "hello" (5 chars < 15)
        assert!(!is_meaningful("[MUSIC] hello"));
    }

    #[test]
    fn rejects_repetition_of_one_word() {
        // 1 distinct word < MIN_DISTINCT_WORDS even though >15 chars
        assert!(!is_meaningful("you you you you you you you you"));
    }

    #[test]
    fn rejects_three_distinct_words() {
        // exactly MIN_DISTINCT_WORDS - 1 distinct words
        assert!(!is_meaningful("hello world hello world hello world"));
    }

    // ---- accepts: real meeting snippets ---------------------------------

    #[test]
    fn accepts_short_real_turn() {
        // "sounds good, ship it tomorrow" -> 5 distinct words, 29 chars
        assert!(is_meaningful("Sounds good, ship it tomorrow."));
    }

    #[test]
    fn accepts_normal_sentence() {
        assert!(is_meaningful(
            "Alice will handle QA and Bob will cover the copy rewrite by Friday."
        ));
    }

    #[test]
    fn accepts_real_speech_interleaved_with_markers() {
        // Markers stripped; remaining speech is still meaningful.
        assert!(is_meaningful(
            "[BLANK_AUDIO] okay so we agreed to ship the redesign by friday [MUSIC]"
        ));
    }

    #[test]
    fn accepts_non_english_if_long_enough() {
        // Length + distinct-word gate is language-agnostic.
        assert!(is_meaningful(
            "Hola equipo, vamos a lanzar el rediseno el viernes que viene."
        ));
    }

    // ---- helper behavior -------------------------------------------------

    #[test]
    fn strip_markers_preserves_word_spacing() {
        // Adjacent words across a stripped marker should not be glued.
        let stripped = strip_non_speech_markers("hello[MUSIC]world");
        let collapsed = collapse_whitespace(&stripped);
        assert_eq!(collapsed, "hello world");
    }

    #[test]
    fn distinct_word_count_is_case_insensitive() {
        assert_eq!(distinct_word_count("Ship It ship it SHIP IT"), 2);
    }

    #[test]
    fn normalize_trims_outer_punctuation() {
        assert_eq!(normalize_for_blacklist(" You! "), "you");
        assert_eq!(normalize_for_blacklist("Thank you."), "thank you");
    }
}
