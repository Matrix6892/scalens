//! Subscription-only Claude Opus compatibility adapter.
//!
//! This module keeps the existing MCP and local-state contracts while moving
//! their implementation into the same Rust runtime as the rest of Orch.

pub mod claude;
pub mod e3;
pub mod error;
pub mod mcp;
pub mod policy;
pub mod prepared;
pub mod profile;
pub mod worktree;

pub mod jobs;
