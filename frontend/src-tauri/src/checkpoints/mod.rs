//! Post-meeting checkpoints: the bulleted next-steps card shown at the
//! top-right after a meeting ends.
//!
//! Layout (filled in over subsequent commits):
//! - [`config`]    runtime constants (proxy URL, model, prompt version)
//! - `types`       Rust mirrors of the proxy's wire shapes + view types
//! - `client`      HTTP client that talks to the `/v1/checkpoints` proxy
//! - `generator`   orchestrates: fetch transcript -> call proxy -> persist
//! - `commands`    Tauri command surface exposed to the frontend
//!
//! Mirrors the [`crate::followup`] module's shape 1:1 so readers familiar
//! with one feature can navigate the other without surprise.

pub mod client;
pub mod commands;
pub mod config;
pub mod generator;
pub mod types;
