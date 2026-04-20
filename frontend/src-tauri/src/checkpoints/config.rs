//! Runtime constants for the checkpoints feature.
//!
//! Intentionally hardcoded for v0, same as [`crate::followup::config`]. The
//! product is opinionated: users do not configure the proxy URL, model, or
//! prompt — those are product decisions that ship with the binary.
//!
//! The proxy base URL is shared with the follow-up feature; only the path
//! differs, so we read from the same compile-time env var.

/// Base URL of the vra-agent backend proxy. Override at compile time with
/// `VRA_AGENT_BACKEND_URL=https://...` if a developer needs to point a build
/// at a local or staging proxy.
pub const PROXY_BASE_URL: &str = match option_env!("VRA_AGENT_BACKEND_URL") {
    Some(url) => url,
    None => "https://vra-agent-production.up.railway.app",
};

/// Path of the checkpoints endpoint on the proxy.
pub const CHECKPOINTS_PATH: &str = "/v1/checkpoints";

/// Snapshot of which model the proxy is configured to use. Persisted with
/// each generated job so analytics / debugging can correlate model -> output.
/// The proxy is the source of truth — if these drift, persisted rows will
/// record what the *app* believed; the proxy still uses its own constant.
pub const CHECKPOINTS_MODEL: &str = "gpt-5.4-mini";

/// Snapshot of the prompt version the proxy ships. Bumped here in lockstep
/// with `CHECKPOINTS_PROMPT_VERSION` in backend/src/llm/checkpointsPrompt.ts.
pub const PROMPT_VERSION: &str = "v1";

/// Hard cap on transcript characters sent to the proxy. Mirrors the proxy's
/// own zod limit so we fail fast locally instead of round-tripping a 400.
pub const MAX_TRANSCRIPT_CHARS: usize = 500_000;
