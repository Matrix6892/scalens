//! Subscription-only Claude Opus compatibility adapter.
//!
//! This module keeps the existing MCP and local-state contracts while moving
//! their implementation into the same Rust runtime as the rest of Scalens.

pub mod admission_refusal;
pub mod claude;
pub mod cooldown;
pub mod e3;
pub mod error;
pub mod evidence;
pub mod execution;
pub mod harness_pin;
pub mod mcp;
pub mod policy;
pub mod prepared;
pub(crate) mod process;
pub mod profile;
pub mod redact;
pub mod self_check;
pub mod workplace;
pub mod worktree;
pub mod workspace_history;

pub mod jobs;
