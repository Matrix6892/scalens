//! Compatibility alias for the canonical `scalens` binary.
//!
//! Same implementation, same commands and same exit codes; only the program
//! label differs, so existing `orch ...` callers keep their exact output.

fn main() {
    session_command_center_preview::cli::main("orch");
}
