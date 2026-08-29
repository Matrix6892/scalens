use std::fs;
use std::os::unix::fs::symlink;

use session_command_center_preview::activation::{
    ActivationError, ActivationMode, ActivationRequest, activate,
};

fn fixture() -> (tempfile::TempDir, ActivationRequest) {
    let temporary = tempfile::tempdir().unwrap();
    let repository_root = temporary.path().join("repository");
    let codex_root = temporary.path().join("codex");
    fs::create_dir_all(
        repository_root
            .join("plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness"),
    )
    .unwrap();
    fs::create_dir_all(repository_root.join("src/delegate-to-opus")).unwrap();
    (
        temporary,
        ActivationRequest {
            repository_root,
            codex_root,
            mode: ActivationMode::Check,
        },
    )
}

#[test]
fn check_requires_both_exact_links() {
    let (_temporary, request) = fixture();
    let error = activate(&request).unwrap_err();
    assert!(matches!(error, ActivationError::MissingTarget(_)));
}

#[test]
fn apply_creates_both_links_and_check_accepts_them() {
    let (_temporary, mut request) = fixture();
    request.mode = ActivationMode::Apply;
    let applied = activate(&request).unwrap();
    assert!(applied.skills.iter().all(|skill| skill.created));

    request.mode = ActivationMode::Check;
    let checked = activate(&request).unwrap();
    assert!(checked.skills.iter().all(|skill| !skill.created));
}

#[test]
fn occupied_second_target_prevents_partial_activation() {
    let (_temporary, mut request) = fixture();
    let occupied = request.codex_root.join("skills/delegate-to-opus");
    fs::create_dir_all(&occupied).unwrap();
    request.mode = ActivationMode::Apply;

    let error = activate(&request).unwrap_err();
    assert!(matches!(error, ActivationError::OccupiedTarget(path) if path == occupied));
    assert!(
        !request
            .codex_root
            .join("skills/orchestrate-deepseek-harness")
            .exists()
    );
}

#[test]
fn wrong_and_broken_links_fail_closed() {
    let (_temporary, request) = fixture();
    let skills = request.codex_root.join("skills");
    fs::create_dir_all(&skills).unwrap();
    let target = skills.join("orchestrate-deepseek-harness");
    let wrong = request.repository_root.join("wrong");
    fs::create_dir(&wrong).unwrap();
    symlink(&wrong, &target).unwrap();
    assert!(matches!(
        activate(&request).unwrap_err(),
        ActivationError::WrongTarget { .. }
    ));

    fs::remove_file(&target).unwrap();
    symlink(request.repository_root.join("missing"), &target).unwrap();
    assert!(matches!(
        activate(&request).unwrap_err(),
        ActivationError::BrokenSymlink(_)
    ));
}
