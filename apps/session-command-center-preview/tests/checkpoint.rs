use std::fs;
use std::path::{Path, PathBuf};

use session_command_center_preview::p00::checkpoint::Checkpoint;
use tempfile::TempDir;

fn fixture() -> (TempDir, Checkpoint, PathBuf, PathBuf) {
    let temporary = TempDir::new().expect("tempdir");
    let route = temporary.path().join("route.json");
    let epoch = temporary.path().join("epoch.json");
    fs::write(&route, b"route").expect("route");
    fs::write(&epoch, b"epoch").expect("epoch");
    let checkpoint = Checkpoint::new(temporary.path().join("checkpoint.json"));
    (temporary, checkpoint, route, epoch)
}

fn evidence(root: &Path, names: &[&str]) -> Vec<(String, PathBuf)> {
    fs::create_dir_all(root).expect("evidence directory");
    names
        .iter()
        .map(|name| {
            let path = root.join(format!("{name}.json"));
            fs::write(&path, format!("{name}\n")).expect("evidence");
            ((*name).to_owned(), path)
        })
        .collect()
}

#[test]
fn direct_acceptance_path_is_hash_chained_and_rehashes_evidence() {
    let (temporary, checkpoint, route, epoch) = fixture();
    checkpoint
        .init("run-1", &route, &epoch)
        .expect("checkpoint init");
    checkpoint
        .advance(
            "understanding_bound",
            &evidence(
                temporary.path(),
                &["understanding_receipt", "identity_receipt"],
            ),
            None,
        )
        .expect("understanding");
    let attempt = evidence(temporary.path(), &["attempt_receipt", "artifact_receipt"]);
    checkpoint
        .advance("attempt_1_bound", &attempt, Some(&"a".repeat(64)))
        .expect("attempt");
    checkpoint
        .advance(
            "gates_1_passed",
            &evidence(temporary.path(), &["gate_bundle"]),
            Some(&"a".repeat(64)),
        )
        .expect("gates");
    checkpoint
        .advance(
            "critic_1_bound",
            &evidence(temporary.path(), &["critic_receipt"]),
            Some(&"a".repeat(64)),
        )
        .expect("critic");
    checkpoint
        .advance(
            "accepted",
            &evidence(temporary.path(), &["sol_acceptance"]),
            Some(&"a".repeat(64)),
        )
        .expect("accept");
    let verified = checkpoint.verify().expect("verify");
    assert_eq!(verified["valid"], true);
    assert_eq!(verified["state"], "accepted");
    assert_eq!(verified["sequence"], 5);
    assert_eq!(verified["active_artifact_epoch"], "a".repeat(64));
    fs::write(&attempt[0].1, b"tampered").expect("tamper evidence");
    assert!(checkpoint.verify().is_err());
}

#[test]
fn one_repair_must_bind_a_new_artifact_epoch() {
    let (temporary, checkpoint, route, epoch) = fixture();
    checkpoint.init("run-2", &route, &epoch).expect("init");
    for (state, names, artifact) in [
        (
            "understanding_bound",
            vec!["understanding_receipt", "identity_receipt"],
            None,
        ),
        (
            "attempt_1_bound",
            vec!["attempt_receipt", "artifact_receipt"],
            Some("a".repeat(64)),
        ),
        ("gates_1_passed", vec!["gate_bundle"], Some("a".repeat(64))),
        (
            "critic_1_bound",
            vec!["critic_receipt"],
            Some("a".repeat(64)),
        ),
    ] {
        checkpoint
            .advance(
                state,
                &evidence(temporary.path(), &names),
                artifact.as_deref(),
            )
            .expect(state);
    }
    checkpoint
        .advance(
            "repair_planned",
            &evidence(temporary.path(), &["sol_repair_authorization"]),
            None,
        )
        .expect("repair plan");
    let same_epoch = evidence(
        &temporary.path().join("second-attempt"),
        &["attempt_receipt", "artifact_receipt"],
    );
    assert!(
        checkpoint
            .advance("attempt_2_bound", &same_epoch, Some(&"a".repeat(64)))
            .is_err()
    );
    checkpoint
        .advance("attempt_2_bound", &same_epoch, Some(&"b".repeat(64)))
        .expect("second attempt");
    assert_eq!(checkpoint.verify().expect("verify")["repair_count"], 1);
}

#[test]
fn illegal_transition_and_duplicate_evidence_role_fail_closed() {
    let (temporary, checkpoint, route, epoch) = fixture();
    checkpoint.init("run-3", &route, &epoch).expect("init");
    assert!(
        checkpoint
            .advance(
                "attempt_1_bound",
                &evidence(temporary.path(), &["attempt_receipt", "artifact_receipt"]),
                Some(&"a".repeat(64)),
            )
            .is_err()
    );
    let shared = temporary.path().join("shared.json");
    fs::write(&shared, b"shared").expect("shared");
    assert!(
        checkpoint
            .advance(
                "understanding_bound",
                &[
                    ("understanding_receipt".to_owned(), shared.clone()),
                    ("identity_receipt".to_owned(), shared),
                ],
                None,
            )
            .is_err()
    );
}
