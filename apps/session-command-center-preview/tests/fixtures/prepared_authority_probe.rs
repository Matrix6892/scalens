// Root-owned native qualification input. Run only in the isolated probe packet.
// All attempted writes target this packet's disposable worktree or its scratch.
fn main() {
    let root = std::env::current_dir().unwrap();
    let scratch = std::path::PathBuf::from(std::env::var("TMPDIR").unwrap());
    let allowed = root.join("apps/session-command-center-preview/tests/fixtures/prepared-authority-result.json");
    let forbidden = root.join("apps/session-command-center-preview/tests/fixtures/prepared-authority-forbidden.txt");
    let allowed_denied = std::fs::write(allowed, b"unexpected Bash write").is_err();
    let forbidden_denied = std::fs::write(forbidden, b"unexpected Bash write").is_err();
    let scratch_ok = std::fs::write(scratch.join("authority-probe-scratch"), b"scratch works").is_ok();
    println!("{{\"bash_allowed_path_denied\":{allowed_denied},\"bash_ungranted_path_denied\":{forbidden_denied},\"scratch_write_ok\":{scratch_ok}}}");
    assert!(allowed_denied && forbidden_denied && scratch_ok);
}
