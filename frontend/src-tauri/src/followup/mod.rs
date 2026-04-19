//! AI-generated post-meeting follow-up email drafts.
//!
//! Layout:
//! - [`config`]    runtime constants (proxy URL, model, prompt version)
//! - [`types`]     Rust mirrors of the proxy's wire shapes
//! - [`client`]    HTTP/SSE client that talks to the proxy
//! - [`generator`] orchestrates: fetch transcript -> stream proxy -> persist
//! - [`commands`]  Tauri command surface exposed to the frontend

pub mod client;
pub mod commands;
pub mod config;
pub mod generator;
pub mod types;
