//! HTTP/SSE client that talks to the vra-agent backend proxy.

use std::time::Duration;

use reqwest::Client;

use super::config::PROXY_BASE_URL;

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
        let http = Client::builder()
            // Connect timeout is short: if we can't reach the proxy quickly
            // we want to surface that to the user rather than spin.
            .connect_timeout(Duration::from_secs(10))
            // Total request timeout has to fit a full LLM completion. The
            // proxy itself will end the stream as soon as the model is done.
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

    pub(crate) fn http(&self) -> &Client {
        &self.http
    }
}
