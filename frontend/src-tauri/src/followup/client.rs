//! HTTP client that talks to the vra-agent backend proxy.

use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use reqwest::{Client, StatusCode};
use serde::Serialize;

use super::config::{api_secret, DRAFT_FOLLOWUP_PATH, PROXY_BASE_URL};
use super::types::FollowupDoneEvent;

/// Thin wrapper around a configured `reqwest::Client` pointed at the
/// vra-agent proxy. Stateless — safe to construct per call, but the
/// underlying connection pool benefits from reuse so the caller usually
/// holds a single instance for the app lifetime.
pub struct ProxyLlmClient {
    http: Client,
    base_url: String,
}

impl Default for ProxyLlmClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ProxyLlmClient {
    pub fn new() -> Self {
        // Bake the bearer token into default_headers so every request — not
        // just the current draft_followup path — automatically carries it.
        // HeaderValue::from_str accepts ASCII visible chars; openssl-generated
        // hex secrets satisfy that, so this unwrap is safe for anything that
        // passed build.rs injection. If someone hand-edits .env with a bad
        // value we want to fail loudly at startup rather than silently drop
        // the header.
        let mut default_headers = HeaderMap::new();
        let auth_value = HeaderValue::from_str(&format!("Bearer {}", api_secret()))
            .expect("VRA_AGENT_API_SECRET contains characters invalid in an HTTP header");
        default_headers.insert(AUTHORIZATION, auth_value);

        let http = Client::builder()
            .default_headers(default_headers)
            // Connect timeout is short: if we can't reach the proxy quickly
            // we want to surface that to the user rather than spin.
            .connect_timeout(Duration::from_secs(10))
            // Total request timeout has to fit a full LLM completion.
            .timeout(Duration::from_secs(120))
            .build()
            .expect("reqwest client must build with default config");

        Self {
            http,
            base_url: PROXY_BASE_URL.to_string(),
        }
    }

    /// Exposed for tests / advanced callers that need to point at a custom
    /// proxy URL (e.g. local backend during development).
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let mut client = Self::new();
        client.base_url = base_url.into();
        client
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Same as [`draft_followup`], but retries the request once on transient
    /// failures (timeout, connect error, 5xx). Permanent failures (4xx, JSON
    /// parse, etc.) propagate immediately.
    pub async fn draft_followup_with_retry(
        &self,
        req: DraftFollowupRequest,
    ) -> Result<FollowupDoneEvent> {
        match self.draft_followup(req.clone()).await {
            Ok(done) => Ok(done),
            Err(e) if is_transient_error(&e) => {
                log::warn!(
                    "[followup] proxy call failed transiently, retrying once: {e:#}"
                );
                tokio::time::sleep(Duration::from_millis(750)).await;
                self.draft_followup(req).await
            }
            Err(e) => Err(e),
        }
    }

    /// Issue `POST /v1/draft-followup` and wait for the full draft. The proxy
    /// blocks until OpenAI returns; this call typically takes a few seconds.
    pub async fn draft_followup(
        &self,
        req: DraftFollowupRequest,
    ) -> Result<FollowupDoneEvent> {
        let url = format!("{}{}", self.base_url, DRAFT_FOLLOWUP_PATH);

        let resp = self
            .http
            .post(&url)
            .json(&req)
            .send()
            .await
            .with_context(|| format!("POST {url} failed"))?;

        let status = resp.status();
        if !status.is_success() {
            // Surface the proxy's JSON error body if it sent one.
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!(
                "proxy returned HTTP {status}{}",
                if body.is_empty() {
                    String::new()
                } else {
                    format!(": {body}")
                }
            ));
        }

        let done: FollowupDoneEvent = resp
            .json()
            .await
            .context("proxy returned non-JSON or schema-incompatible body")?;

        Ok(done)
    }
}

/// Wire body for `POST /v1/draft-followup`. Mirrors the zod schema the proxy
/// validates against — keep them in sync.
#[derive(Debug, Clone, Serialize)]
pub struct DraftFollowupRequest {
    #[serde(rename = "meetingId")]
    pub meeting_id: String,
    pub title: String,
    pub transcript: String,
}

/// Heuristic: should this error make us try once more?
///
/// We retry transient transport-level failures (timeouts, connect errors,
/// 5xx responses) but NOT permanent failures (4xx, schema parse errors,
/// invalid request, out-of-quota signaled as a 4xx). The rule of thumb:
/// if a second attempt with the same input might succeed, it's transient.
pub fn is_transient_error(err: &anyhow::Error) -> bool {
    for cause in err.chain() {
        if let Some(req_err) = cause.downcast_ref::<reqwest::Error>() {
            if req_err.is_timeout() || req_err.is_connect() {
                return true;
            }
            if let Some(status) = req_err.status() {
                return status.is_server_error();
            }
        }
    }

    // Our own "proxy returned HTTP NNN" wrapper: parse the status if present.
    let msg = err.to_string();
    if let Some(rest) = msg.strip_prefix("proxy returned HTTP ") {
        if let Some(code_str) = rest.split_whitespace().next() {
            if let Ok(code) = code_str.parse::<u16>() {
                return StatusCode::from_u16(code)
                    .map(|s| s.is_server_error())
                    .unwrap_or(false);
            }
        }
    }

    false
}
