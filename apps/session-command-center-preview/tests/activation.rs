use std::fs;
use std::os::unix::fs::symlink;

use session_command_center_preview::activation::{
    ActivationError, ActivationMode, ActivationRequest, activate,
};

fn fixture() -> (tempfile::TempDir, ActivationRequest) {
    let temporary = tempfile::tempdir().unwrap();
    let repository_root = temporary.path().join("repository");
    let codex_root = temporary.path().join("codex");
    fs::create_dir_all(repository_root.join("plugins/scalens/skills/scalens")).unwrap();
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
fn check_requires_the_exact_canonical_link() {
    let (_temporary, request) = fixture();
    let error = activate(&request).unwrap_err();
    assert!(matches!(error, ActivationError::MissingTarget(_)));
}

#[test]
fn apply_creates_the_link_and_check_accepts_it() {
    let (_temporary, mut request) = fixture();
    request.mode = ActivationMode::Apply;
    let applied = activate(&request).unwrap();
    assert_eq!(applied.skills.len(), 1);
    assert_eq!(applied.skills[0].name, "scalens");
    assert!(applied.skills.iter().all(|skill| skill.created));

    request.mode = ActivationMode::Check;
    let checked = activate(&request).unwrap();
    assert!(checked.skills.iter().all(|skill| !skill.created));
}

#[test]
fn occupied_target_prevents_activation() {
    let (_temporary, mut request) = fixture();
    let occupied = request.codex_root.join("skills/scalens");
    fs::create_dir_all(&occupied).unwrap();
    request.mode = ActivationMode::Apply;

    let error = activate(&request).unwrap_err();
    assert!(matches!(error, ActivationError::OccupiedTarget(path) if path == occupied));
}

#[test]
fn retired_skill_sources_are_not_activated() {
    let (_temporary, mut request) = fixture();
    fs::create_dir_all(request.repository_root.join("src/delegate-to-opus")).unwrap();
    request.mode = ActivationMode::Apply;
    let applied = activate(&request).unwrap();
    assert_eq!(applied.skills.len(), 1);
    assert!(
        !request
            .codex_root
            .join("skills/delegate-to-opus")
            .symlink_metadata()
            .is_ok()
    );
}

#[test]
fn wrong_and_broken_links_fail_closed() {
    let (_temporary, request) = fixture();
    let skills = request.codex_root.join("skills");
    fs::create_dir_all(&skills).unwrap();
    let target = skills.join("scalens");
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
