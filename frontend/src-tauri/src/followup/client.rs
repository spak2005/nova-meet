//! HTTP/SSE client that talks to the vra-agent backend proxy.

use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use async_stream::try_stream;
use futures_util::{Stream, StreamExt};
use reqwest::{Client, StatusCode};
use serde::Serialize;

use super::config::{DRAFT_FOLLOWUP_PATH, PROXY_BASE_URL};
use super::types::{FollowupDoneEvent, FollowupErrorEvent, FollowupTokenEvent};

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

    /// Same as [`draft_followup_stream`], but retries the *initial connection*
    /// once on transient failures (timeout, connect error, 5xx). Mid-stream
    /// failures are NOT retried because we may have already yielded tokens
    /// to the caller and replaying them would corrupt the UI.
    pub async fn draft_followup_stream_with_retry(
        &self,
        req: DraftFollowupRequest,
    ) -> Result<impl Stream<Item = Result<RawSseEvent>> + Send> {
        match self.draft_followup_stream(req.clone()).await {
            Ok(stream) => Ok(stream),
            Err(e) if is_transient_error(&e) => {
                log::warn!(
                    "[followup] proxy connect failed transiently, retrying once: {e:#}"
                );
                tokio::time::sleep(Duration::from_millis(750)).await;
                self.draft_followup_stream(req).await
            }
            Err(e) => Err(e),
        }
    }

    /// Issue `POST /v1/draft-followup` and return a stream of raw SSE events
    /// as the proxy emits them. The stream ends when the connection closes
    /// (i.e. the proxy sent its `done` event and hung up).
    ///
    /// Each yielded item is a single fully-buffered `RawSseEvent`. SSE parsing
    /// is intentionally minimal: we accept `event:` and `data:` lines, blank
    /// line as separator, no comments, no multi-line `data:` accumulation.
    /// The proxy emits one `data:` per event so this is sufficient.
    pub async fn draft_followup_stream(
        &self,
        req: DraftFollowupRequest,
    ) -> Result<impl Stream<Item = Result<RawSseEvent>> + Send> {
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
            // Try to surface the proxy's JSON error body if it sent one.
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

        let mut byte_stream = resp.bytes_stream();

        Ok(try_stream! {
            let mut buf: Vec<u8> = Vec::with_capacity(4096);
            let mut current = PartialEvent::default();

            while let Some(chunk) = byte_stream.next().await {
                let bytes = chunk.context("proxy stream interrupted")?;
                buf.extend_from_slice(&bytes);

                // Drain whole lines from the buffer.
                while let Some(nl) = buf.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buf.drain(..=nl).collect();
                    let line = std::str::from_utf8(&line)
                        .context("proxy emitted non-utf8 SSE line")?
                        .trim_end_matches(['\n', '\r']);

                    if line.is_empty() {
                        if let Some(ev) = current.take() {
                            yield ev;
                        }
                    } else if let Some(rest) = line.strip_prefix("event:") {
                        current.event = rest.trim().to_string();
                    } else if let Some(rest) = line.strip_prefix("data:") {
                        current.data = rest.trim().to_string();
                    }
                    // anything else (comments, retries) is ignored in v0
                }
            }

            if let Some(ev) = current.take() {
                yield ev;
            }
        })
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

/// One fully-formed Server-Sent Event after parsing. The `event` name is what
/// the proxy emits (`token`, `done`, `error`); `data` is the raw JSON string
/// that the typed-event layer below deserialises.
#[derive(Debug, Clone)]
pub struct RawSseEvent {
    pub event: String,
    pub data: String,
}

/// Typed view of one SSE event from the proxy.
///
/// Anything the proxy emits that is not one of the documented event names is
/// surfaced as `Unknown` so the generator (A17) can log + ignore it without
/// blowing up the stream.
#[derive(Debug, Clone)]
pub enum FollowupEvent {
    Token(FollowupTokenEvent),
    Done(FollowupDoneEvent),
    Error(FollowupErrorEvent),
    Unknown { event: String, data: String },
}

impl RawSseEvent {
    /// Decode a raw SSE event into its typed variant by inspecting the event
    /// name and parsing `data` as JSON. Returns an error if the JSON shape
    /// for a *known* event name does not match.
    pub fn into_followup_event(self) -> Result<FollowupEvent> {
        match self.event.as_str() {
            "token" => {
                let parsed: FollowupTokenEvent = serde_json::from_str(&self.data)
                    .with_context(|| format!("invalid token event payload: {}", self.data))?;
                Ok(FollowupEvent::Token(parsed))
            }
            "done" => {
                let parsed: FollowupDoneEvent = serde_json::from_str(&self.data)
                    .with_context(|| format!("invalid done event payload: {}", self.data))?;
                Ok(FollowupEvent::Done(parsed))
            }
            "error" => {
                let parsed: FollowupErrorEvent = serde_json::from_str(&self.data)
                    .with_context(|| format!("invalid error event payload: {}", self.data))?;
                Ok(FollowupEvent::Error(parsed))
            }
            "" => Err(anyhow!("SSE event with empty name; data: {}", self.data)),
            _ => Ok(FollowupEvent::Unknown {
                event: self.event,
                data: self.data,
            }),
        }
    }
}

#[derive(Default)]
struct PartialEvent {
    event: String,
    data: String,
}

impl PartialEvent {
    fn take(&mut self) -> Option<RawSseEvent> {
        if self.event.is_empty() && self.data.is_empty() {
            return None;
        }
        let out = RawSseEvent {
            event: std::mem::take(&mut self.event),
            data: std::mem::take(&mut self.data),
        };
        Some(out)
    }
}

/// Heuristic: should this error make us try once more?
///
/// We retry transient transport-level failures (timeouts, connect errors,
/// 5xx responses) but NOT permanent failures (4xx, schema parse errors,
/// invalid request, out-of-quota signaled as a 4xx). The rule of thumb:
/// if a second attempt with the same input might succeed, it's transient.
pub fn is_transient_error(err: &anyhow::Error) -> bool {
    // Walk the error chain looking for things we recognise.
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
