use session_command_center_preview::p00::*;
use sha2::{Digest, Sha256};

const EPOCH: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const WORKER: &str = "worker-b6";
const CRITIC: &str = "critic-c2";
const SOL: &str = "sol-root";

fn hex_digest(seed: u8) -> String {
    hex::encode(Sha256::digest([seed]))
}

fn hex40(seed: u8) -> String {
    hex_digest(seed)[..40].to_owned()
}

fn verifier_step(checkpoint_sha256: &str) -> AdapterStep {
    AdapterStep {
        label: "p00-checkpoint-verify".to_owned(),
        origin: EvidenceOrigin::BootstrapExternal,
        executable_sha256: hex_digest(1),
        script_sha256: hex_digest(2),
        argv_sha256: hex_digest(3),
        input_sha256: checkpoint_sha256.to_owned(),
        output_sha256: hex_digest(4),
        exit_code: 0,
    }
}

fn checkpoint(artifact_epoch: &str) -> CheckpointEvidence {
    let checkpoint_sha256 = hex_digest(9);
    CheckpointEvidence {
        origin: EvidenceOrigin::BootstrapExternal,
        valid: true,
        state: "accepted".to_owned(),
        repair_count: 0,
        active_artifact_epoch: artifact_epoch.to_owned(),
        last_entry_digest: hex_digest(10),
        checkpoint_sha256: checkpoint_sha256.clone(),
        verifier: verifier_step(&checkpoint_sha256),
    }
}

fn passed_gate(name: &str) -> FrozenGate {
    FrozenGate {
        name: name.to_owned(),
        epoch: EPOCH.to_owned(),
        passed: true,
        evidence_sha256: hex_digest(11),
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

#[test]
fn either_root_uses_legacy_fields_but_only_the_assigned_actor_adjudicates() {
    for root in ["gpt-5.6-sol:root-session", "gpt-6-astra:root-session"] {
        let mut request = base_request();
        request.sol = root.to_owned();
        let mut reviewed_finding = finding("root-identity", false, false);
        reviewed_finding.sol_adjudications[0].adjudicated_by = root.to_owned();
        request.findings = vec![reviewed_finding];
        let wire = serde_json::to_value(&request).unwrap();
        assert_eq!(wire["sol"], root);
        let decoded: ReviewRequest = serde_json::from_value(wire).unwrap();
        assert!(review(&decoded).is_ok());

        // A different actor, even a supported model, cannot sign for this Root.
        request.findings[0].sol_adjudications[0].adjudicated_by = "other-root-session".to_owned();
        assert!(matches!(
            review(&request),
            Err(P00Error::MissingSolAdjudication { .. })
        ));

        request.findings[0].sol_adjudications[0].adjudicated_by = root.to_owned();
        request.worker = root.to_owned();
        assert!(review(&request).is_err());
        request.worker = WORKER.to_owned();
        request.critic = root.to_owned();
        assert!(review(&request).is_err());
    }
}

fn git_receipt(checkpoint_sha256: &str, artifact_epoch: &str) -> GitReceipt {
    GitReceipt {
        schema_version: 1,
        status: "committed".to_owned(),
        checkpoint_sha256: checkpoint_sha256.to_owned(),
        artifact_manifest_sha256: artifact_epoch.to_owned(),
        baseline_commit: hex40(200),
        branch: "codex/ox8-b6-rust".to_owned(),
        commit: hex40(201),
        tree: hex40(202),
        source_epoch: GitBeforeAfter {
            before: hex_digest(210),
            after: hex_digest(210),
        },
        remote_refs_sha256: GitBeforeAfter {
            before: hex_digest(211),
            after: hex_digest(211),
        },
        effects: GitEffectFlags {
            push: false,
            pr: false,
            merge: false,
            deploy: false,
        },
    }
}

fn complete_cost() -> CompleteCostEvidence {
    CompleteCostEvidence {
        first_pass: "orch/evidence/first-pass".to_owned(),
        rework: "orch/evidence/rework".to_owned(),
        wall_time: "orch/evidence/wall-time".to_owned(),
        model_usage: "orch/evidence/model-usage".to_owned(),
        cache_reads: "orch/evidence/cache-reads".to_owned(),
        waiting: "orch/evidence/waiting".to_owned(),
        critic: "orch/evidence/critic".to_owned(),
        sol_review: "orch/evidence/sol-review".to_owned(),
        integration: "orch/evidence/integration".to_owned(),
        escaped_defects: "orch/evidence/escaped-defects-none".to_owned(),
    }
}

fn closure_input() -> ClosureCandidateInput {
    let cp = checkpoint(EPOCH);
    ClosureCandidateInput {
        epoch: EPOCH.to_owned(),
        checkpoint: cp.clone(),
        review: base_request(),
        cost: complete_cost(),
        learning_observation_handle: "orch/learning/delegation-confidence".to_owned(),
        unresolved_work: vec!["none recorded".to_owned()],
        git: git_receipt(&cp.checkpoint_sha256, EPOCH),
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
fn a_green_helper_cannot_replace_a_failed_or_stale_required_product_gate() {
    let mut request = base_request();
    request.gates = vec![
        passed_gate("helper-fixture"),
        passed_gate("required-product-path"),
    ];
    // These are Root-frozen facts, not a claim that P00 recognizes whether a
    // command actually exercised the product. All required gates must hold.
    assert_eq!(
        review(&request).expect("current green gates"),
        ReviewOutcome::Accept
    );

    request.gates[1].passed = false;
    assert_eq!(
        review(&request).expect("the helper remains green"),
        ReviewOutcome::Reject {
            reason: RejectReason::FailedGate {
                gate: "required-product-path".to_owned()
            }
        }
    );

    request.gates[1].passed = true;
    request.gates[1].epoch = "previous-product-artifact".to_owned();
    assert_eq!(
        review(&request).expect("the helper is current but the product gate is stale"),
        ReviewOutcome::Reject {
            reason: RejectReason::FailedGate {
                gate: "required-product-path".to_owned()
            }
        }
    );
}

#[test]
fn root_holdout_every_required_gate_must_pass_in_each_position() {
    for bits in 0..8u8 {
        let mut request = base_request();
        request.gates = ["product", "helper", "delivery"]
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                let mut gate = passed_gate(name);
                gate.passed = bits & (1 << index) != 0;
                gate
            })
            .collect();
        let outcome = review(&request).unwrap();
        if bits == 7 {
            assert_eq!(outcome, ReviewOutcome::Accept);
        } else {
            assert!(matches!(
                outcome,
                ReviewOutcome::Reject {
                    reason: RejectReason::FailedGate { .. }
                }
            ));
        }
    }
}

#[test]
fn self_critic_blank_and_duplicate_actors_are_contract_errors() {
    let mut self_critic = base_request();
    self_critic.critic = WORKER.to_owned();
    assert_eq!(review(&self_critic), Err(P00Error::SelfCritic));

    let mut blank = base_request();
    blank.worker = "  ".to_owned();
    assert_eq!(review(&blank), Err(P00Error::BlankActor));

    let mut sol_as_worker = base_request();
    sol_as_worker.sol = WORKER.to_owned();
    assert_eq!(
        review(&sol_as_worker),
        Err(P00Error::DuplicateActor {
            detail: "sol equals worker"
        })
    );

    let mut sol_as_critic = base_request();
    sol_as_critic.sol = CRITIC.to_owned();
    assert_eq!(
        review(&sol_as_critic),
        Err(P00Error::DuplicateActor {
            detail: "sol equals critic"
        })
    );

    let mut no_gates = base_request();
    no_gates.gates.clear();
    assert_eq!(review(&no_gates), Err(P00Error::NoFrozenGates));
}

#[test]
fn frozen_gates_require_identity_and_evidence_digest() {
    let mut unnamed = base_request();
    unnamed.gates[0].name = "  ".to_owned();
    assert_eq!(
        review(&unnamed),
        Err(P00Error::InvalidGate {
            detail: "gate identity is blank"
        })
    );

    let mut undigested = base_request();
    undigested.gates[0].evidence_sha256 = "not-a-digest".to_owned();
    assert_eq!(
        review(&undigested),
        Err(P00Error::InvalidGate {
            detail: "gate evidence digest must be exactly 64 lowercase hex characters"
        })
    );
}

#[test]
fn repair_ceiling_holds_even_without_findings() {
    let mut over = base_request();
    over.completed_repairs = 2;
    assert_eq!(
        review(&over),
        Err(P00Error::RepairCeilingExceeded {
            completed_repairs: 2
        })
    );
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

    let mut duplicate_ids = base_request();
    duplicate_ids.findings.push(finding("f1", false, true));
    duplicate_ids.findings.push(finding("f1", false, true));
    assert_eq!(
        review(&duplicate_ids),
        Err(P00Error::DuplicateFindingId {
            finding_id: "f1".to_owned()
        })
    );

    let mut blank_id = base_request();
    blank_id.findings.push(finding("  ", false, true));
    assert_eq!(review(&blank_id), Err(P00Error::BlankFindingId));
}

#[test]
fn finding_validation_precedes_failed_gate_decision() {
    let mut duplicate = base_request();
    duplicate.gates[0].passed = false;
    duplicate.findings.push(Finding {
        sol_adjudications: vec![
            SolAdjudication {
                finding_id: "f1".to_owned(),
                confirmed: true,
                adjudicated_by: SOL.to_owned(),
            },
            SolAdjudication {
                finding_id: "other".to_owned(),
                confirmed: false,
                adjudicated_by: SOL.to_owned(),
            },
        ],
        ..finding("f1", true, true)
    });
    assert_eq!(
        review(&duplicate),
        Err(P00Error::DuplicateSolAdjudication {
            finding_id: "f1".to_owned()
        })
    );

    let mut foreign = base_request();
    foreign.gates[0].epoch = "ep-0".to_owned();
    foreign.findings.push(Finding {
        sol_adjudications: vec![SolAdjudication {
            finding_id: "f1".to_owned(),
            confirmed: true,
            adjudicated_by: WORKER.to_owned(),
        }],
        ..finding("f1", true, true)
    });
    assert_eq!(
        review(&foreign),
        Err(P00Error::MissingSolAdjudication {
            finding_id: "f1".to_owned()
        })
    );
}

#[test]
fn verifier_input_binds_the_real_checkpoint_file_digest() {
    let cp = checkpoint(EPOCH);
    assert_eq!(verify_checkpoint(&cp).unwrap(), cp.checkpoint_sha256);

    let mut unbound = cp.clone();
    unbound.verifier.input_sha256 = hex_digest(12);
    assert_eq!(
        verify_checkpoint(&unbound),
        Err(P00Error::VerifierInputMismatch)
    );
}

#[test]
fn untrusted_or_malformed_checkpoint_evidence_fails_closed() {
    let mut invalid = checkpoint(EPOCH);
    invalid.valid = false;
    assert_eq!(
        verify_checkpoint(&invalid),
        Err(P00Error::CheckpointNotValid)
    );

    let mut staged = checkpoint(EPOCH);
    staged.state = "critic_1_bound".to_owned();
    assert_eq!(
        verify_checkpoint(&staged),
        Err(P00Error::CheckpointNotAccepted {
            state: "critic_1_bound".to_owned()
        })
    );

    let mut over_repaired = checkpoint(EPOCH);
    over_repaired.repair_count = 2;
    assert_eq!(
        verify_checkpoint(&over_repaired),
        Err(P00Error::CheckpointRepairCountInvalid { repair_count: 2 })
    );

    let mut bad_entry = checkpoint(EPOCH);
    bad_entry.last_entry_digest = "zz".to_owned();
    assert_eq!(
        verify_checkpoint(&bad_entry),
        Err(P00Error::InvalidDigest {
            field: "last_entry_digest"
        })
    );

    let mut padded_identity = checkpoint(EPOCH);
    padded_identity.verifier.label = " padded ".to_owned();
    assert_eq!(
        verify_checkpoint(&padded_identity),
        Err(P00Error::InvalidAdapterIdentity)
    );

    let mut exited = checkpoint(EPOCH);
    exited.verifier.exit_code = 3;
    assert!(matches!(
        verify_checkpoint(&exited),
        Err(P00Error::NonZeroExit { .. })
    ));

    let mut bad_script = checkpoint(EPOCH);
    bad_script.verifier.script_sha256 = "zz".to_owned();
    assert_eq!(
        verify_checkpoint(&bad_script),
        Err(P00Error::InvalidDigest {
            field: "script_sha256"
        })
    );
}

#[test]
fn epochs_and_git_digest_mismatches_fail_closed() {
    let mut input = closure_input();
    input.checkpoint.active_artifact_epoch = hex_digest(30);
    assert!(matches!(
        emit_closure(&input),
        Err(P00Error::EpochMismatch { .. })
    ));

    let mut input = closure_input();
    input.review.epoch = hex_digest(31);
    assert!(matches!(
        emit_closure(&input),
        Err(P00Error::EpochMismatch { .. })
    ));

    let mut input = closure_input();
    input.git.checkpoint_sha256 = hex_digest(255);
    assert!(matches!(
        emit_closure(&input),
        Err(P00Error::UntrustedGitReceipt { .. })
    ));
}

#[test]
fn repair_counts_are_bound_across_review_and_checkpoint() {
    let mut input = closure_input();
    input.review.completed_repairs = 1;
    assert_eq!(
        emit_closure(&input),
        Err(P00Error::RepairCountMismatch {
            review: 1,
            checkpoint: 0
        })
    );

    let mut repaired = closure_input();
    repaired.checkpoint.repair_count = 1;
    repaired.review.completed_repairs = 1;
    assert!(emit_closure(&repaired).is_ok());
}

#[test]
fn every_cost_dimension_requires_a_nonblank_handle() {
    type CostMutation = (&'static str, fn(&mut CompleteCostEvidence));
    let mutations: [CostMutation; 10] = [
        ("first_pass", |c| c.first_pass = String::new()),
        ("rework", |c| c.rework = String::new()),
        ("wall_time", |c| c.wall_time = String::new()),
        ("model_usage", |c| c.model_usage = String::new()),
        ("cache_reads", |c| c.cache_reads = String::new()),
        ("waiting", |c| c.waiting = String::new()),
        ("critic", |c| c.critic = String::new()),
        ("sol_review", |c| c.sol_review = String::new()),
        ("integration", |c| c.integration = String::new()),
        ("escaped_defects", |c| c.escaped_defects = String::new()),
    ];
    for (dimension, mutate) in mutations {
        let mut input = closure_input();
        mutate(&mut input.cost);
        assert_eq!(
            emit_closure(&input),
            Err(P00Error::IncompleteCostVector { dimension }),
            "expected rejection for {dimension}"
        );
    }
}

#[test]
fn nonlocal_drifted_or_remote_git_receipts_are_rejected() {
    type GitMutation = (&'static str, fn(&mut GitReceipt));
    let mutations: [GitMutation; 15] = [
        ("wrong_schema", |r| r.schema_version = 2),
        ("not_committed", |r| r.status = "staged".to_owned()),
        ("wrong_branch", |r| r.branch = "main".to_owned()),
        ("short_baseline", |r| {
            r.baseline_commit = "abc123".to_owned()
        }),
        ("short_commit", |r| r.commit = "abc123".to_owned()),
        ("short_tree", |r| r.tree = hex40(220)[..39].to_owned()),
        ("mixed_object_formats", |r| r.tree = hex_digest(220)),
        ("uppercase_object_id", |r| r.commit = "A".repeat(40)),
        ("source_drift", |r| r.source_epoch.after = hex_digest(221)),
        ("remote_drift", |r| {
            r.remote_refs_sha256.after = hex_digest(222)
        }),
        ("pushed", |r| r.effects.push = true),
        ("pr_created", |r| r.effects.pr = true),
        ("merged", |r| r.effects.merge = true),
        ("deployed", |r| r.effects.deploy = true),
        ("wrong_manifest", |r| {
            r.artifact_manifest_sha256 = hex_digest(223)
        }),
    ];
    for (name, mutate) in mutations {
        let mut input = closure_input();
        mutate(&mut input.git);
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
fn before_git_validation_is_real_and_shared_with_closure_emission() {
    fn preflight(input: &ClosureCandidateInput) -> Result<(), P00Error> {
        validate_before_git(
            &input.epoch,
            &input.checkpoint,
            &input.review,
            &input.cost,
            &input.learning_observation_handle,
            &input.unresolved_work,
        )
    }

    let mut invalid_git_only = closure_input();
    invalid_git_only.git.status = "synthetic".to_owned();
    assert!(preflight(&invalid_git_only).is_ok());
    assert!(matches!(
        emit_closure(&invalid_git_only),
        Err(P00Error::UntrustedGitReceipt { .. })
    ));

    type Mutation = (&'static str, fn(&mut ClosureCandidateInput));
    let mutations: [Mutation; 4] = [
        ("self_critic", |input| {
            input.review.critic = input.review.worker.clone()
        }),
        ("stale_review_epoch", |input| {
            input.review.epoch = hex_digest(201)
        }),
        ("incomplete_cost", |input| input.cost.model_usage.clear()),
        ("blank_learning", |input| {
            input.learning_observation_handle.clear()
        }),
    ];
    for (name, mutate) in mutations {
        let mut input = closure_input();
        mutate(&mut input);
        let before_git = preflight(&input).expect_err(name);
        assert_eq!(emit_closure(&input).expect_err(name), before_git, "{name}");
    }
}

#[test]
fn accepted_closure_candidate_is_byte_deterministic_and_serializable() {
    let mut input = closure_input();
    input
        .review
        .findings
        .push(finding("f-dismissed", false, true));

    let first = emit_closure(&input).unwrap();
    let second = emit_closure(&input).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        serde_json::to_string(&first).unwrap(),
        serde_json::to_string(&second).unwrap()
    );

    let json = serde_json::to_string(&first).unwrap();
    assert!(json.contains("\"bootstrap_external\""));
    assert!(json.contains("\"accept\""));
    let parsed: P00ClosureCandidate = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, first);

    assert_eq!(first.review_decision, ReviewDecision::Accept);
    assert_eq!(first.epoch, EPOCH);
    assert_eq!(first.worker, WORKER);
    assert_eq!(first.critic, CRITIC);
    assert_eq!(first.sol, SOL);
    assert_eq!(first.checkpoint, input.checkpoint);
    assert_eq!(first.checkpoint.checkpoint_sha256, hex_digest(9));
    assert_eq!(first.checkpoint.verifier.input_sha256, hex_digest(9));
    assert_eq!(first.git, input.git);
    assert_eq!(first.cost, input.cost);
    assert_eq!(first.gates, input.review.gates);
    assert_eq!(first.findings, input.review.findings);
    assert_eq!(first.completed_repairs, 0);
    assert_eq!(first.findings.len(), 1);
    assert!(!first.findings[0].sol_adjudications[0].confirmed);

    assert!(emit_closure(&closure_input()).is_ok());
}
