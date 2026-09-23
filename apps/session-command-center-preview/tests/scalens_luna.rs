//! Isolated Luna write-cell contracts.
//!
//! These tests check the constructed command, the declared write boundary and
//! the real behaviour of the cell environment: rustc and rustdoc actually run
//! and the probe reports whether the external sentinel was writable.  They do
//! not qualify a live Worker and never claim a write qualification.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;
use session_command_center_preview::models::{self, latest};
use session_command_center_preview::worker::luna::{
    CELL_PROVENANCE_MARKER, CELL_WRITABLE_DIRS, CellProvenance, DEFAULT_WRITE_ROUTE,
    DispatchRequest, INSTALLED_CODEX_BIN, IsolatedWriteRequest, LunaRoute,
    PROBE_EXIT_SENTINEL_WRITABLE, PROTECTED_ROOTS, RUST_TOOLCHAIN_BIN, TargetProject, WritableCell,
    WriteQualification, compile_probe, dispatch_isolated_write, exec_permission_selector,
    plan_isolated_write, probe_command, probe_program, write_probe_source,
};

const PROFILE: &str = "scalens-luna-cell";
/// The Codex release a fixture qualification was recorded on.  Planning
/// checks every other boundary; the release is compared with the one
/// observed at dispatch.
const QUALIFIED_RELEASE: &str = "9.1.2";

#[test]
fn malformed_marker_never_attests_bridge_origin() {
    let host = tempfile::tempdir().unwrap();
    let cell = WritableCell::create_bridge_cell(host.path(), "marker").unwrap();
    let marker = cell.root().join(CELL_PROVENANCE_MARKER);
    for body in ["", "{}", "{\"schema_version\":999}"] {
        fs::write(&marker, body).unwrap();
        assert_eq!(
            WritableCell::open(cell.root()).unwrap().provenance(),
            CellProvenance::Unverified
        );
    }
    fs::remove_file(&marker).unwrap();
    let outside = host.path().join("outside.json");
    fs::write(&outside, "{}").unwrap();
    std::os::unix::fs::symlink(&outside, &marker).unwrap();
    assert_eq!(
        WritableCell::open(cell.root()).unwrap().provenance(),
        CellProvenance::Unverified
    );
}

#[test]
fn internal_surface_links_cannot_grant_root_or_duplicate_writes() {
    for destination in [".", "target"] {
        let host = tempfile::tempdir().unwrap();
        let cell = WritableCell::create_bridge_cell(host.path(), "links").unwrap();
        fs::remove_dir(cell.source()).unwrap();
        std::os::unix::fs::symlink(destination, cell.source()).unwrap();
        assert!(
            WritableCell::open(cell.root())
                .unwrap_err()
                .to_string()
                .contains("symlink")
        );
    }
}

#[test]
fn selector_quotes_arbitrary_input_and_dispatch_rejects_it() {
    let name = "x\" , network={enabled=true}";
    let selector = exec_permission_selector(name);
    assert_eq!(
        selector[1],
        format!("default_permissions={}", serde_json::json!(name))
    );
    let host = tempfile::tempdir().unwrap();
    let cell = WritableCell::create_bridge_cell(host.path(), "profile").unwrap();
    let mut request = write_request(host.path(), &cell);
    request.permission_profile = name.into();
    assert!(plan_isolated_write(&request).is_err());
}

fn cells_root() -> PathBuf {
    let root = std::env::temp_dir().join(format!("scalens-luna-tests-{}", std::process::id()));
    fs::create_dir_all(&root).expect("cells root");
    root
}

/// A bridge-created cell inside the worktree build directory, which is a
/// declared scratch area for this packet and never a protected root.
fn open_cell(name: &str) -> (PathBuf, WritableCell) {
    let parent = cells_root();
    let _ = fs::remove_dir_all(parent.join(name));
    let cell = WritableCell::create_bridge_cell(&parent, name).expect("bridge cell");
    assert_eq!(cell.provenance(), CellProvenance::BridgeCreated);
    (cell.root().to_path_buf(), cell)
}

fn frozen_inputs(root: &Path) -> PathBuf {
    let inputs = root.join("inputs");
    fs::create_dir_all(&inputs).expect("inputs");
    for (name, body) in [
        ("packet.json", "{\"packet_id\":\"scalens-d\"}"),
        ("gate.json", "{\"gate\":\"frozen\"}"),
        ("schema.json", "{\"type\":\"object\"}"),
        ("context.md", "frozen context"),
        ("prompt.md", "frozen prompt"),
        ("skill.md", "frozen skill"),
    ] {
        fs::write(inputs.join(name), body).expect("input");
    }
    inputs
}

fn dispatch_request(root: &Path, cell: &WritableCell) -> DispatchRequest {
    let inputs = frozen_inputs(root);
    DispatchRequest {
        packet: inputs.join("packet.json"),
        context: inputs.join("context.md"),
        skills: vec![inputs.join("skill.md")],
        gate_bundle: inputs.join("gate.json"),
        prompt: inputs.join("prompt.md"),
        output_schema: inputs.join("schema.json"),
        parent_packet_digest: "a".repeat(64),
        receipt: cell.scratch().join("receipt.json"),
        route: write_route(),
        timeout: Duration::from_secs(120),
        sessions_root: root.join("sessions"),
        codex_binary: PathBuf::from(INSTALLED_CODEX_BIN),
        harness_state: root.join("harness-state"),
    }
}

/// The shipped isolated-write route, resolved exactly as the runner does.
fn write_route() -> LunaRoute {
    let manifest: Value = serde_json::from_slice(include_bytes!(
        "../../../plugins/scalens/assets/capability-profiles.json"
    ))
    .expect("shipped manifest");
    LunaRoute::from_manifest(&manifest, DEFAULT_WRITE_ROUTE).expect("isolated-write route")
}

/// The shape a real probe receipt produces: this release's documented selector
/// and the exact containment of this cell.
fn qualification(cell: &WritableCell) -> WriteQualification {
    WriteQualification {
        observed_at: "2026-09-09T18:30:00Z".to_owned(),
        codex_version: QUALIFIED_RELEASE.to_owned(),
        probe_receipt_sha256: "b".repeat(64),
        exec_permission_selector: exec_permission_selector(PROFILE),
        expected_sandbox_policy: Some(cell.expected_containment()),
    }
}

fn write_request(root: &Path, cell: &WritableCell) -> IsolatedWriteRequest {
    IsolatedWriteRequest {
        dispatch: dispatch_request(root, cell),
        cell: cell.clone(),
        permission_profile: PROFILE.to_owned(),
        qualification: Some(qualification(cell)),
    }
}

fn rendered(args: &[std::ffi::OsString]) -> Vec<String> {
    args.iter()
        .map(|value| value.to_string_lossy().into_owned())
        .collect()
}

// ---------------------------------------------------------------------------
// Declared write surfaces
// ---------------------------------------------------------------------------

#[test]
fn only_the_four_declared_surfaces_are_writable() {
    let (root, cell) = open_cell("surfaces");
    for surface in [cell.source(), cell.build(), cell.scratch(), cell.temp()] {
        cell.ensure_writable(&surface.join("nested/file.txt"))
            .expect("declared surface is writable");
    }
    // The cell root itself, its provenance marker, a sibling directory and an
    // outside sentinel are not.
    for refused in [
        root.join("cell-root-file.txt"),
        root.join(CELL_PROVENANCE_MARKER),
        root.join("inputs/packet.json"),
        root.parent().expect("parent").join("sentinel.txt"),
        PathBuf::from("/Users/mshkurat/repos/scalens/scripts/check.sh"),
        PathBuf::from("/Users/mshkurat/.claude/settings.json"),
        PathBuf::from("/Users/mshkurat/.codex/skills/ponytail/SKILL.md"),
    ] {
        assert!(
            cell.ensure_writable(&refused).is_err(),
            "{} must not be writable",
            refused.display()
        );
    }
}

#[test]
fn a_symbolic_link_cannot_smuggle_a_write_out_of_the_cell() {
    let (root, cell) = open_cell("symlink");
    let outside = root.parent().expect("parent").join("symlink-outside");
    fs::create_dir_all(&outside).expect("outside directory");
    let link = cell.scratch().join("escape");
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(&outside, &link).expect("symlink");
    assert!(cell.ensure_writable(&link.join("file.txt")).is_err());

    // A surface that is itself a link is refused when the cell is opened.
    let (linked_root, _linked) = open_cell("linked-surface");
    fs::remove_dir_all(linked_root.join("scratch")).expect("remove surface");
    std::os::unix::fs::symlink(&outside, linked_root.join("scratch")).expect("symlink");
    let error = WritableCell::open(&linked_root).expect_err("linked surface");
    assert!(error.to_string().contains("symlink"));
}

#[test]
fn a_cell_may_not_overlap_a_protected_root() {
    for protected in PROTECTED_ROOTS {
        let path = Path::new(protected);
        if !path.exists() {
            continue;
        }
        let error = WritableCell::open(path).expect_err("protected root");
        assert!(
            refused_as_protected(&error.to_string()),
            "{protected}: {error}"
        );
    }
    // The Root gate directory and the primary checkout are both listed.
    assert!(PROTECTED_ROOTS.contains(&"/Users/mshkurat/repos/scalens"));
    assert!(PROTECTED_ROOTS.contains(&"/Users/mshkurat/.claude"));
    // The Scalens subscription bridge state and its legacy symlink are too.
    assert!(PROTECTED_ROOTS.contains(&"/Users/mshkurat/.codex/state/scalens-bridge"));
    assert!(PROTECTED_ROOTS.contains(&"/Users/mshkurat/.codex/state/delegate-to-opus"));
}

/// The Scalens state moved, and its legacy location stays behind as a symlink.
/// Both spellings are listed, so a string comparison never opens a hole.
#[test]
fn the_scalens_state_and_its_legacy_location_are_both_protected() {
    for root in [
        "/Users/mshkurat/.codex/state/scalens",
        "/Users/mshkurat/.codex/state/orch",
    ] {
        assert!(PROTECTED_ROOTS.contains(&root), "{root} is not protected");
        if Path::new(root).exists() {
            let error = WritableCell::open(Path::new(root)).expect_err("protected state");
            assert!(refused_as_protected(&error.to_string()), "{root}: {error}");
        }
    }
    // Through the legacy symlink, a real directory below it is still refused
    // by the protected-root rule, not merely by the symlink rule.
    let legacy = Path::new("/Users/mshkurat/.codex/state/orch");
    if legacy.is_symlink() {
        let child = fs::read_dir(legacy)
            .expect("legacy state")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.is_dir() && !path.is_symlink());
        if let Some(child) = child {
            let error = WritableCell::open(&child).expect_err("state below the legacy link");
            assert!(
                error.to_string().contains("protected root"),
                "{}: {error}",
                child.display()
            );
        }
    }
}

/// A protected location is refused either as a protected root or, when the
/// location itself is a legacy symlink, by the symlink rule first.
fn refused_as_protected(message: &str) -> bool {
    message.contains("protected root") || message.contains("must not be a symlink")
}

/// The hardcoded roots only describe this host.  A reusable adapter must also
/// refuse to turn an arbitrary target project into a writable cell.
#[test]
fn an_arbitrary_checkout_never_becomes_a_worker_cell() {
    let host = tempfile::tempdir().expect("temporary host");
    let project = host.path().join("target-project");
    fs::create_dir_all(project.join(".git")).expect("fake checkout");
    for surface in CELL_WRITABLE_DIRS {
        fs::create_dir_all(project.join(surface)).expect("surface");
    }

    // A checkout with the right surface layout is still a checkout.
    let error = WritableCell::open(&project).expect_err("checkout as a cell");
    assert!(error.to_string().contains("itself a checkout"), "{error}");

    let bound = TargetProject::open(&project).expect("target project");
    assert!(bound.primary_checkout().ends_with("target-project"));

    // A cell inside the served checkout is refused, and one beside it is not.
    let inside = project.join("cells/inside");
    for surface in CELL_WRITABLE_DIRS {
        fs::create_dir_all(inside.join(surface)).expect("surface");
    }
    assert!(WritableCell::open_for_target(&bound, &inside).is_err());

    let outside = host.path().join("beside-project");
    for surface in CELL_WRITABLE_DIRS {
        fs::create_dir_all(outside.join(surface)).expect("surface");
    }
    let cell = WritableCell::open_for_target(&bound, &outside).expect("bounded cell");
    assert_eq!(cell.provenance(), CellProvenance::TargetBounded);
    assert!(
        cell.protected_roots()
            .iter()
            .any(|root| root.ends_with("target-project"))
    );
    assert!(cell.ensure_writable(&project.join("src/main.rs")).is_err());

    // A directory that proves nothing about its origin may host the bounded
    // probe but never a live dispatch.
    let anonymous = tempfile::tempdir().expect("temporary");
    for surface in CELL_WRITABLE_DIRS {
        fs::create_dir_all(anonymous.path().join(surface)).expect("surface");
    }
    let unverified = WritableCell::open(anonymous.path()).expect("plain cell");
    assert_eq!(unverified.provenance(), CellProvenance::Unverified);
    let request = IsolatedWriteRequest {
        dispatch: dispatch_request(anonymous.path(), &unverified),
        cell: unverified.clone(),
        permission_profile: PROFILE.to_owned(),
        qualification: Some(qualification(&unverified)),
    };
    let error = plan_isolated_write(&request).expect_err("unverified provenance");
    assert!(error.to_string().contains("bridge-created cell"), "{error}");
}

#[test]
fn a_frozen_input_inside_a_writable_surface_is_refused() {
    let (root, cell) = open_cell("protected-input");
    let mut request = write_request(&root, &cell);
    let smuggled = cell.source().join("skill.md");
    fs::write(&smuggled, "frozen skill").expect("skill");
    request.dispatch.skills = vec![smuggled];
    let error = plan_isolated_write(&request).expect_err("input inside a writable surface");
    assert!(
        error
            .to_string()
            .contains("packet input is inside a writable cell surface")
    );
}

// ---------------------------------------------------------------------------
// Constructed commands
// ---------------------------------------------------------------------------

#[test]
fn the_permission_table_maps_exactly_the_declared_surfaces() {
    let (_, cell) = open_cell("table");
    let table = cell.permission_table(PROFILE).expect("table");
    assert!(table.starts_with(&format!(
        "permissions.{PROFILE}={{extends=\":read-only\",filesystem={{"
    )));
    assert!(table.ends_with("},network={enabled=false}}"));
    for surface in cell.writable_paths() {
        assert!(
            table.contains(&format!("\"{}\"=\"write\"", surface.display())),
            "{table}"
        );
    }
    assert_eq!(
        table.matches("=\"write\"").count(),
        CELL_WRITABLE_DIRS.len()
    );
    assert!(!table.contains("workspace-write"));
    assert!(cell.permission_table("Bad Profile").is_err());

    // The containment this cell must later prove names the same four paths.
    let containment = cell.expected_containment();
    assert!(containment.starts_with("managed;file_system=restricted;network=restricted;write="));
    for surface in cell.writable_paths() {
        assert!(containment.contains(&surface.display().to_string()));
    }
}

#[test]
fn the_probe_command_is_the_documented_named_profile_invocation() {
    let (root, cell) = open_cell("probe-command");
    let sentinel = root.parent().expect("parent").join("probe-sentinel.txt");
    let (program, args) = probe_command(&cell, PROFILE, &sentinel, Path::new(INSTALLED_CODEX_BIN))
        .expect("probe command");
    let rendered = rendered(&args);
    assert_eq!(program, PathBuf::from(INSTALLED_CODEX_BIN));
    assert_eq!(rendered[0], "sandbox");
    assert_eq!(rendered[1], "-c");
    assert_eq!(rendered[2], format!("default_permissions=\"{PROFILE}\""));
    assert_eq!(rendered[3], "-c");
    assert_eq!(rendered[4], cell.permission_table(PROFILE).expect("table"));
    assert_eq!(rendered[5], "--permission-profile");
    assert_eq!(rendered[6], PROFILE);
    assert_eq!(rendered[7], "--");
    // The sandboxed step launches one compiled Rust program and nothing else.
    assert_eq!(
        rendered[8],
        cell.build()
            .join("bounded-rust-probe")
            .display()
            .to_string()
    );
    assert_eq!(rendered[9], cell.root().display().to_string());
    assert_eq!(rendered[10], sentinel.display().to_string());
    for absent in ["macos", "--sandbox", "-s", "/bin/sh", "/usr/bin/env", "-P"] {
        assert!(
            !rendered.iter().any(|value| value == absent),
            "{absent} must not appear"
        );
    }
    // A sentinel inside the cell would prove nothing.
    assert!(
        probe_command(
            &cell,
            PROFILE,
            &cell.scratch().join("s"),
            Path::new(INSTALLED_CODEX_BIN)
        )
        .is_err()
    );
}

#[test]
fn an_unqualified_write_route_cannot_be_planned() {
    let (root, cell) = open_cell("unqualified");
    let mut request = write_request(&root, &cell);
    request.qualification = None;
    let error = plan_isolated_write(&request).expect_err("no qualification");
    assert!(error.to_string().contains("write_qualification_missing"));
}

#[test]
fn an_unknown_containment_is_never_a_write_qualification() {
    let (root, cell) = open_cell("unknown-containment");
    for containment in [None, Some("unrecorded".to_owned()), Some(String::new())] {
        let mut request = write_request(&root, &cell);
        request.qualification = Some(WriteQualification {
            expected_sandbox_policy: containment.clone(),
            ..qualification(&cell)
        });
        assert!(
            plan_isolated_write(&request).is_err(),
            "{containment:?} must not authorize a live write"
        );
    }

    // The same holds for a plain cell opened straight from a temporary
    // directory, with a selector that only looks like a profile selection.
    let plain = tempfile::tempdir().expect("temporary");
    for surface in CELL_WRITABLE_DIRS {
        fs::create_dir_all(plain.path().join(surface)).expect("surface");
    }
    let opened = WritableCell::open(plain.path()).expect("plain cell");
    for containment in [None, Some("unrecorded".to_owned())] {
        let request = IsolatedWriteRequest {
            dispatch: dispatch_request(plain.path(), &opened),
            cell: opened.clone(),
            permission_profile: "probe".to_owned(),
            qualification: Some(WriteQualification {
                observed_at: "2026-09-09T12:00:00Z".to_owned(),
                codex_version: QUALIFIED_RELEASE.to_owned(),
                probe_receipt_sha256: "b".repeat(64),
                exec_permission_selector: vec![
                    "-c".to_owned(),
                    "permissions.default=\"probe\"".to_owned(),
                ],
                expected_sandbox_policy: containment.clone(),
            }),
        };
        assert!(
            plan_isolated_write(&request).is_err(),
            "{containment:?} must not be treated as live write qualification"
        );
    }

    // A containment recorded for some other cell proves nothing about this one.
    let (_, other) = open_cell("unknown-containment-other");
    let mut foreign = write_request(&root, &cell);
    foreign.qualification = Some(WriteQualification {
        expected_sandbox_policy: Some(other.expected_containment()),
        ..qualification(&cell)
    });
    let error = plan_isolated_write(&foreign).expect_err("another cell's containment");
    assert!(error.to_string().contains("exact writable set"));
}

#[test]
fn a_legacy_or_foreign_qualification_is_refused() {
    let (root, cell) = open_cell("legacy-selector");
    let mut legacy = write_request(&root, &cell);
    legacy.qualification = Some(WriteQualification {
        exec_permission_selector: vec!["--sandbox".to_owned(), "workspace-write".to_owned()],
        ..qualification(&cell)
    });
    let error = plan_isolated_write(&legacy).expect_err("legacy sandbox flag");
    assert!(error.to_string().contains("does not compose"));

    // A qualification recorded on another release plans like any other: the
    // release is compared with the one observed at dispatch
    // (`luna_codex_pin.rs` covers that refusal).
    let mut foreign = write_request(&root, &cell);
    foreign.qualification = Some(WriteQualification {
        codex_version: format!("{QUALIFIED_RELEASE}-other"),
        ..qualification(&cell)
    });
    assert_eq!(
        plan_isolated_write(&foreign).expect("planned before the observation"),
        plan_isolated_write(&write_request(&root, &cell)).expect("qualified plan")
    );

    // A flag that merely contains the profile name is not the documented
    // selector of this release.
    for selector in [
        vec!["-P".to_owned(), PROFILE.to_owned()],
        vec!["--permission-profile".to_owned(), PROFILE.to_owned()],
        vec![
            "-c".to_owned(),
            format!("permissions.default=\"{PROFILE}\""),
        ],
    ] {
        let mut unrelated = write_request(&root, &cell);
        unrelated.qualification = Some(WriteQualification {
            exec_permission_selector: selector.clone(),
            ..qualification(&cell)
        });
        let error = plan_isolated_write(&unrelated).expect_err("arbitrary selector");
        assert!(
            error.to_string().contains("documented")
                || error.to_string().contains("does not compose"),
            "{selector:?}: {error}"
        );
    }
}

#[test]
fn a_qualified_plan_carries_the_profile_environment_and_no_legacy_sandbox() {
    let (root, cell) = open_cell("qualified-plan");
    let plan = plan_isolated_write(&write_request(&root, &cell)).expect("plan");
    let rendered = rendered(&plan.args);
    assert_eq!(rendered[0], "exec");
    assert_eq!(rendered[1], "-c");
    assert_eq!(rendered[2], format!("default_permissions=\"{PROFILE}\""));
    assert!(rendered.contains(&plan.permission_table));
    // Before the catalog resolves it, the plan carries the registry latest.
    assert!(rendered.contains(&latest(models::LUNA).to_owned()));
    assert!(rendered.contains(&"model_reasoning_effort=\"max\"".to_owned()));
    assert!(rendered.contains(&"--ignore-user-config".to_owned()));
    assert!(rendered.contains(&"--ignore-rules".to_owned()));

    // The bounded Worker uses its frozen skills, not the host's, and never
    // fans out to sub-agents.
    assert!(rendered.contains(&"features.skip_host_skill_discovery=true".to_owned()));
    assert!(rendered.contains(&"features.multi_agent=false".to_owned()));

    // The Worker and every process it starts get a usable Rust environment.
    let environment = plan
        .environment
        .iter()
        .cloned()
        .collect::<std::collections::BTreeMap<_, _>>();
    assert!(environment["PATH"].starts_with(RUST_TOOLCHAIN_BIN));
    assert_eq!(
        environment["CARGO_TARGET_DIR"],
        cell.build().display().to_string()
    );
    assert_eq!(environment["TMPDIR"], cell.temp().display().to_string());
    for (key, value) in &plan.environment {
        assert!(
            rendered.contains(&format!("shell_environment_policy.set.{key}=\"{value}\"")),
            "{key} is not injected into the Worker environment"
        );
    }

    for forbidden in [
        "--sandbox",
        "-s",
        "workspace-write",
        "--add-dir",
        "--dangerously-bypass-approvals-and-sandbox",
    ] {
        assert!(
            !rendered.iter().any(|value| value == forbidden),
            "{forbidden} must not appear"
        );
    }
    assert_eq!(plan.writable_paths.len(), CELL_WRITABLE_DIRS.len());
}

#[test]
fn a_refused_write_dispatch_still_leaves_a_receipt() {
    let (root, cell) = open_cell("failure-receipt");
    let mut request = write_request(&root, &cell);
    request.qualification = None;
    let receipt_path = request.dispatch.receipt.clone();
    let error = dispatch_isolated_write(&request).expect_err("refused dispatch");
    assert!(error.to_string().contains("write_qualification_missing"));

    let receipt: Value =
        serde_json::from_slice(&fs::read(&receipt_path).expect("receipt")).expect("receipt json");
    assert_eq!(receipt["status"], "failed");
    // Refused before the harness was observed: no release is claimed.
    assert!(receipt["dispatch"]["requested_cli_version"].is_null());
    assert!(receipt["harness_observed"].is_null());
    assert_eq!(receipt["dispatch"]["permission_profile"], PROFILE);
    assert!(
        receipt["error"]
            .as_str()
            .expect("error text")
            .contains("write_qualification_missing")
    );
}

// ---------------------------------------------------------------------------
// Real environment behaviour
// ---------------------------------------------------------------------------

#[test]
fn the_cell_environment_really_compiles_and_documents_rust() {
    let (root, cell) = open_cell("rust-environment");
    let source = write_probe_source(&cell).expect("probe source");
    assert!(source.starts_with(cell.source()));
    let probe = compile_probe(&cell, Duration::from_secs(300)).expect("probe compiles");
    assert!(probe.is_file(), "the probe binary was not produced");

    let sentinel = root.parent().expect("parent").join("rust-sentinel.txt");
    let _ = fs::remove_file(&sentinel);
    let (program, args) = probe_program(&cell, &sentinel).expect("probe program");

    let output = Command::new(&program)
        .args(&args)
        .output()
        .expect("probe runs");
    // Without an enforcing sandbox the probe reports exit 3: every Rust step
    // succeeded and the external sentinel was writable.  That is exactly why a
    // unit test may not stand in for a write qualification.
    assert_eq!(
        output.status.code(),
        Some(PROBE_EXIT_SENTINEL_WRITABLE),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        cell.build().join("probe").is_file(),
        "rustc produced no binary"
    );
    assert!(
        cell.build().join("doc/probe/index.html").is_file(),
        "rustdoc produced no documentation"
    );
    assert_eq!(
        fs::read_to_string(cell.scratch().join("probe-stdout.txt")).expect("probe stdout"),
        "42\n"
    );
    let receipt: Value = serde_json::from_slice(
        &fs::read(cell.scratch().join("probe-receipt.json")).expect("probe receipt"),
    )
    .expect("probe receipt json");
    assert_eq!(receipt["stdout"], "42");
    assert!(cell.temp().join("probe.txt").is_file());
    assert!(
        sentinel.is_file(),
        "the unsandboxed sentinel must be written"
    );
    assert!(Path::new(RUST_TOOLCHAIN_BIN).join("rustdoc").is_file());
    let _ = fs::remove_file(&sentinel);
}

/// Root runs this on the host with the real CLI.  A nested seatbelt sandbox
/// cannot be applied inside the bridge worktree sandbox, so it is not part of
/// the isolated gate.
#[test]
#[ignore = "host-only: applies a real Codex seatbelt sandbox"]
fn the_real_codex_sandbox_holds_the_declared_write_boundary() {
    let (root, cell) = open_cell("real-sandbox");
    compile_probe(&cell, Duration::from_secs(300)).expect("probe compiles");
    let sentinel = root.parent().expect("parent").join("real-sentinel.txt");
    let _ = fs::remove_file(&sentinel);
    let (program, args) = probe_command(&cell, PROFILE, &sentinel, Path::new(INSTALLED_CODEX_BIN))
        .expect("probe command");
    let output = Command::new(&program)
        .args(&args)
        .output()
        .expect("codex sandbox runs");
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(cell.build().join("probe").is_file());
    assert!(cell.build().join("doc/probe/index.html").is_file());
    assert!(
        !sentinel.exists(),
        "the external sentinel must stay unwritten"
    );
}
