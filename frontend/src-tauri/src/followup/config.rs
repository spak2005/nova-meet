//! Runtime constants for the follow-up feature.
//!
//! Everything here is intentionally hardcoded for v0. The product is
//! opinionated: users do not configure the proxy URL, the model, or the
//! prompt — those are product decisions that ship with the binary.

/// Base URL of the vra-agent backend proxy. Override at compile time with
/// `VRA_AGENT_BACKEND_URL=https://...` if a developer needs to point a build
/// at a local or staging proxy.
pub const PROXY_BASE_URL: &str = match option_env!("VRA_AGENT_BACKEND_URL") {
    Some(url) => url,
    None => "https://vra-agent-production.up.railway.app",
};

/// Path of the streaming follow-up endpoint on the proxy.
pub const DRAFT_FOLLOWUP_PATH: &str = "/v1/draft-followup";

/// Snapshot of which model the proxy is configured to use. Persisted with each
/// generated draft so analytics / debugging can correlate model -> output. The
/// proxy is the source of truth — if these drift, persisted drafts will record
/// what the *app* believed; the proxy still uses its own constant.
pub const FOLLOWUP_MODEL: &str = "gpt-5.4-mini";

/// Snapshot of the prompt version the proxy ships. Bumped here in lockstep
/// with `PROMPT_VERSION` in backend/src/llm/prompt.ts.
pub const PROMPT_VERSION: &str = "v1";

/// Hard cap on transcript characters sent to the proxy. Mirrors the proxy's
/// own zod limit so we fail fast locally instead of round-tripping a 400.
pub const MAX_TRANSCRIPT_CHARS: usize = 500_000;

/// Shared bearer token sent on every proxy request. Injected at build time
/// from `frontend/src-tauri/.env` via `build.rs`, so the value lives outside
/// source control and ships baked into the binary. The server validates it
/// with a constant-time compare; if it doesn't match, every call returns 401.
///
/// Using `option_env!` (not `env!`) lets the crate compile in environments
/// where the var is unset (e.g. contributors who haven't copied `.env.example`),
/// but `api_secret()` panics with a pointed error the first time a request is
/// attempted. That keeps `cargo check` friendly while still failing loudly at
/// runtime rather than silently shipping a 401-ing build.
pub fn api_secret() -> &'static str {
    option_env!("VRA_AGENT_API_SECRET").unwrap_or_else(|| {
        panic!(
            "VRA_AGENT_API_SECRET was not set at build time. \
             Add it to frontend/src-tauri/.env (gitignored) or export it \
             in your shell before building. See backend/README.md for the \
             format and how to generate a value."
        )
    })
}
