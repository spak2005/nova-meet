//! HTTP client that talks to the vra-agent backend proxy's `/v1/checkpoints`
//! endpoint.
//!
//! Structure mirrors [`crate::followup::client`] so the two features share
//! the same retry semantics. The `is_transient_error` heuristic is
//! re-exported from there rather than duplicated.

use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use reqwest::Client;
use serde::Serialize;

use super::config::{CHECKPOINTS_PATH, PROXY_BASE_URL};
use super::types::CheckpointsResponse;
use crate::followup::client::is_transient_error;
use crate::followup::config::api_secret;

/// Thin wrapper around a configured `reqwest::Client` pointed at the
/// vra-agent proxy. Stateless — safe to construct per call, but the
/// underlying connection pool benefits from reuse so the caller usually
/// holds a single instance for the app lifetime.
pub struct ProxyCheckpointsClient {
    http: Client,
    base_url: String,
}

impl Default for ProxyCheckpointsClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ProxyCheckpointsClient {
    pub fn new() -> Self {
        // Shared bearer token for /v1/* — same value used by followup client.
        // Baked at build time via build.rs reading frontend/src-tauri/.env.
        let mut default_headers = HeaderMap::new();
        let auth_value = HeaderValue::from_str(&format!("Bearer {}", api_secret()))
            .expect("VRA_AGENT_API_SECRET contains characters invalid in an HTTP header");
        default_headers.insert(AUTHORIZATION, auth_value);

        let http = Client::builder()
            .default_headers(default_headers)
            // Connect timeout is short: if we can't reach the proxy quickly
            // we want to surface that to the user rather than spin.
            .connect_timeout(Duration::from_secs(10))
            // Total request timeout has to fit a full LLM completion. The
            // checkpoints call is narrower than draft-followup so typically
            // returns in 1-3s, but we keep the same cap for safety.
            .timeout(Duration::from_secs(60))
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

    /// Same as [`generate`], but retries once on transient failures
    /// (timeout, connect error, 5xx). Permanent failures (4xx, JSON parse,
    /// etc.) propagate immediately.
    pub async fn generate_with_retry(
        &self,
        req: CheckpointsRequest,
    ) -> Result<CheckpointsResponse> {
        match self.generate(req.clone()).await {
            Ok(resp) => Ok(resp),
            Err(e) if is_transient_error(&e) => {
                log::warn!(
                    "[checkpoints] proxy call failed transiently, retrying once: {e:#}"
                );
                tokio::time::sleep(Duration::from_millis(750)).await;
                self.generate(req).await
            }
            Err(e) => Err(e),
        }
    }

    /// Issue `POST /v1/checkpoints` and wait for the full response.
    pub async fn generate(
        &self,
        req: CheckpointsRequest,
    ) -> Result<CheckpointsResponse> {
        let url = format!("{}{}", self.base_url, CHECKPOINTS_PATH);

        let resp = self
            .http
            .post(&url)
            .json(&req)
            .send()
            .await
            .with_context(|| format!("POST {url} failed"))?;

        let status = resp.status();
        if !status.is_success() {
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

        let parsed: CheckpointsResponse = resp
            .json()
            .await
            .context("proxy returned non-JSON or schema-incompatible body")?;

        Ok(parsed)
    }
}

/// Wire body for `POST /v1/checkpoints`. Mirrors the zod schema the proxy
/// validates against — keep them in sync.
#[derive(Debug, Clone, Serialize)]
pub struct CheckpointsRequest {
    #[serde(rename = "meetingId")]
    pub meeting_id: String,
    pub title: String,
    pub transcript: String,
}
