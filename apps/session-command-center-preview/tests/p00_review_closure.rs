use session_command_center_preview::p00::*;
use sha2::Digest;

const EPOCH: &str = "ep-1";
const WORKER: &str = "worker-b6";
const CRITIC: &str = "critic-c2";
const SOL: &str = "sol-root";

fn hex_digest(seed: u8) -> String {
    hex::encode(sha2::Sha256::digest([seed]))
}

fn step(seed: u8) -> AdapterStep {
    AdapterStep {
        label: format!("adapter-step-{seed}"),
        origin: EvidenceOrigin::BootstrapExternal,
        executable_sha256: hex_digest(seed),
        script_sha256: hex_digest(seed + 16),
        argv_sha256: hex_digest(seed + 32),
        input_sha256: hex_digest(seed + 48),
        output_sha256: hex_digest(seed + 64),
        exit_code: 0,
    }
}

fn checkpoint(epoch: &str) -> CheckpointEvidence {
    CheckpointEvidence {
        origin: EvidenceOrigin::BootstrapExternal,
        epoch: epoch.to_owned(),
        steps: vec![step(1), step(2)],
    }
}

fn passed_gate(name: &str) -> FrozenGate {
    FrozenGate {
        name: name.to_owned(),
        epoch: EPOCH.to_owned(),
        passed: true,
    }
}

fn finding(id: &str, confirmed: bool, repairable: bool) -> Finding {
    Finding {
        id: id.to_owned(),
        repairable,
        detail: format!("finding {id}"),
        sol_adjudications: vec![SolAdjudication {
            finding_id: id.to_owned(),
            confirmed,
            adjudicated_by: SOL.to_owned(),
        }],
    }
}

fn base_request() -> ReviewRequest {
    ReviewRequest {
        epoch: EPOCH.to_owned(),
        worker: WORKER.to_owned(),
        critic: CRITIC.to_owned(),
        sol: SOL.to_owned(),
        gates: vec![passed_gate("oracle")],
        findings: vec![],
        completed_repairs: 0,
    }
}

fn git_receipt(digest: &str) -> GitReceipt {
    GitReceipt {
        status_committed: true,
        branch: "codex/ox8-b6-rust".to_owned(),
        commit: hex_digest(200)[..40].to_owned(),
        pushed: false,
        pr_created: false,
        merged: false,
        deployed: false,
        checkpoint_digest: digest.to_owned(),
    }
}

fn closure_input() -> ClosureCandidateInput {
    let cp = checkpoint(EPOCH);
    ClosureCandidateInput {
        epoch: EPOCH.to_owned(),
        checkpoint: cp.clone(),
        review: base_request(),
        cost_vector: vec![CostEntry {
            item: "model_usage".to_owned(),
            detail: "observed provider usage evidence".to_owned(),
        }],
        learning_observation_handle: "orch/learning/delegation-confidence".to_owned(),
        unresolved_work: vec!["none recorded".to_owned()],
        git: git_receipt(&checkpoint_digest(&cp)),
    }
}

#[test]
fn dismissed_finding_never_authorizes_repair() {
    let mut request = base_request();
    request.findings.push(finding("f1", false, true));
    assert_eq!(review(&request).unwrap(), ReviewOutcome::Accept);
}

#[test]
fn confirmed_repairable_finding_with_no_prior_repair_yields_one_repair() {
    let mut request = base_request();
    request.findings.push(finding("f1", true, true));
    assert_eq!(
        review(&request).unwrap(),
        ReviewOutcome::OneRepair {
            finding_id: "f1".to_owned()
        }
    );
}

#[test]
fn confirmed_repairable_finding_after_one_repair_is_rejected() {
    let mut request = base_request();
    request.completed_repairs = 1;
    request.findings.push(finding("f1", true, true));
    assert_eq!(
        review(&request).unwrap(),
        ReviewOutcome::Reject {
            reason: RejectReason::RepairExhausted {
                finding_id: "f1".to_owned()
            }
        }
    );
}

#[test]
fn failed_or_foreign_epoch_gate_rejects_review() {
    let mut failing = base_request();
    failing.gates[0].passed = false;
    assert_eq!(
        review(&failing).unwrap(),
        ReviewOutcome::Reject {
            reason: RejectReason::FailedGate {
                gate: "oracle".to_owned()
            }
        }
    );

    let mut foreign_epoch = base_request();
    foreign_epoch.gates[0].epoch = "ep-0".to_owned();
    assert_eq!(
        review(&foreign_epoch).unwrap(),
        ReviewOutcome::Reject {
            reason: RejectReason::FailedGate {
                gate: "oracle".to_owned()
            }
        }
    );

    let mut nonrepairable = base_request();
    nonrepairable.findings.push(finding("f1", true, false));
    assert_eq!(
        review(&nonrepairable).unwrap(),
        ReviewOutcome::Reject {
            reason: RejectReason::ConfirmedNonRepairableFinding {
                finding_id: "f1".to_owned()
            }
        }
    );
}

#[test]
fn self_critic_and_blank_actors_are_contract_errors() {
    let mut self_critic = base_request();
    self_critic.critic = WORKER.to_owned();
    assert_eq!(review(&self_critic), Err(P00Error::SelfCritic));

    let mut blank = base_request();
    blank.worker = "  ".to_owned();
    assert_eq!(review(&blank), Err(P00Error::BlankActor));

    let mut no_gates = base_request();
    no_gates.gates.clear();
    assert_eq!(review(&no_gates), Err(P00Error::NoFrozenGates));
}

#[test]
fn findings_require_exactly_one_sol_adjudication() {
    let mut unsigned = base_request();
    unsigned.findings.push(Finding {
        sol_adjudications: vec![],
        ..finding("f1", true, true)
    });
    assert_eq!(
        review(&unsigned),
        Err(P00Error::MissingSolAdjudication {
            finding_id: "f1".to_owned()
        })
    );

    let mut non_sol = base_request();
    non_sol.findings.push(Finding {
        sol_adjudications: vec![SolAdjudication {
            adjudicated_by: WORKER.to_owned(),
            ..SolAdjudication {
                finding_id: "f1".to_owned(),
                confirmed: true,
                adjudicated_by: SOL.to_owned(),
            }
        }],
        ..finding("f1", true, true)
    });
    assert_eq!(
        review(&non_sol),
        Err(P00Error::MissingSolAdjudication {
            finding_id: "f1".to_owned()
        })
    );

    let mut duplicated = base_request();
    duplicated.findings.push(Finding {
        sol_adjudications: vec![
            SolAdjudication {
                finding_id: "f1".to_owned(),
                confirmed: true,
                adjudicated_by: SOL.to_owned(),
            },
            SolAdjudication {
                finding_id: "f1".to_owned(),
                confirmed: false,
                adjudicated_by: SOL.to_owned(),
            },
        ],
        ..finding("f1", true, true)
    });
    assert_eq!(
        review(&duplicated),
        Err(P00Error::DuplicateSolAdjudication {
            finding_id: "f1".to_owned()
        })
    );

    let mut foreign_id_only = base_request();
    foreign_id_only.findings.push(Finding {
        sol_adjudications: vec![SolAdjudication {
            finding_id: "other".to_owned(),
            confirmed: true,
            adjudicated_by: SOL.to_owned(),
        }],
        ..finding("f1", true, true)
    });
    assert_eq!(
        review(&foreign_id_only),
        Err(P00Error::MissingSolAdjudication {
            finding_id: "f1".to_owned()
        })
    );
}

#[test]
fn epochs_and_digest_mismatches_fail_closed() {
    let mut input = closure_input();
    input.checkpoint.epoch = "ep-9".to_owned();
    assert!(matches!(
        emit_closure(&input),
        Err(P00Error::EpochMismatch { .. })
    ));

    let mut input = closure_input();
    input.review.epoch = "ep-9".to_owned();
    assert!(matches!(
        emit_closure(&input),
        Err(P00Error::EpochMismatch { .. })
    ));

    let mut input = closure_input();
    input.git.checkpoint_digest = hex_digest(255);
    assert!(matches!(
        emit_closure(&input),
        Err(P00Error::UntrustedGitReceipt { .. })
    ));

    let mut bad_step = step(3);
    bad_step.script_sha256 = "zz".to_owned();
    let cp = CheckpointEvidence {
        origin: EvidenceOrigin::BootstrapExternal,
        epoch: EPOCH.to_owned(),
        steps: vec![bad_step],
    };
    assert_eq!(
        verify_checkpoint(&cp),
        Err(P00Error::InvalidDigest {
            step: 0,
            field: "script"
        })
    );

    let mut exited = step(4);
    exited.exit_code = 3;
    let cp = CheckpointEvidence {
        origin: EvidenceOrigin::BootstrapExternal,
        epoch: EPOCH.to_owned(),
        steps: vec![exited],
    };
    assert!(matches!(
        verify_checkpoint(&cp),
        Err(P00Error::NonZeroExit { .. })
    ));

    assert_eq!(
        verify_checkpoint(&CheckpointEvidence {
            origin: EvidenceOrigin::BootstrapExternal,
            epoch: EPOCH.to_owned(),
            steps: vec![],
        }),
        Err(P00Error::EmptyCheckpoint)
    );
}

#[test]
fn nonlocal_or_remote_git_receipts_are_rejected() {
    type GitMutation = (&'static str, fn(&mut GitReceipt));
    let mutations: [GitMutation; 7] = [
        ("uncommitted", |r| r.status_committed = false),
        ("wrong_branch", |r| r.branch = "main".to_owned()),
        ("short_commit", |r| r.commit = "abc123".to_owned()),
        ("pushed", |r| r.pushed = true),
        ("pr_created", |r| r.pr_created = true),
        ("merged", |r| r.merged = true),
        ("deployed", |r| r.deployed = true),
    ];
    for (name, mutate) in mutations {
        let input = closure_input();
        let mut receipt = input.git.clone();
        mutate(&mut receipt);
        let mut input = closure_input();
        input.git = receipt;
        assert!(
            matches!(
                emit_closure(&input),
                Err(P00Error::UntrustedGitReceipt { .. })
            ),
            "expected rejection for {name}"
        );
    }
}

#[test]
fn accepted_closure_candidate_is_byte_deterministic_and_serializable() {
    let mut with_dismissed = closure_input();
    with_dismissed
        .review
        .findings
        .push(finding("f-dismissed", false, true));

    let first = emit_closure(&with_dismissed).unwrap();
    let second = emit_closure(&with_dismissed).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        serde_json::to_string(&first).unwrap(),
        serde_json::to_string(&second).unwrap()
    );

    let json = serde_json::to_string(&first).unwrap();
    assert!(json.contains("\"bootstrap_external\""));
    assert!(json.contains("\"accept\""));
    assert!(
        json.contains(format!("\"checkpoint_digest\":\"{}\"", first.checkpoint_digest).as_str())
    );
    let parsed: P00ClosureCandidate = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, first);

    assert_eq!(first.review_decision, ReviewDecision::Accept);
    assert_eq!(first.worker, WORKER);
    assert_eq!(first.critic, CRITIC);
    assert_eq!(first.sol, SOL);
    assert_eq!(
        first.checkpoint_digest,
        checkpoint_digest(&checkpoint(EPOCH))
    );
    assert_eq!(first.findings.len(), 1);
    assert!(!first.findings[0].confirmed_by_sol);

    assert!(emit_closure(&closure_input()).is_ok());
}
