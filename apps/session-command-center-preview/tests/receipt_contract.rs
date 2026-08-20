use std::fs;
use std::path::Path;

use session_command_center_preview::{DeepSeekHarnessAdapter, ProjectRef, SessionSourceAdapter};
use tempfile::tempdir;

fn opened() -> ProjectRef {
    ProjectRef::new("delegate-to-opus", "/work/delegate-to-opus")
}

fn write_session(root: &Path, dir: &str, id: &str, cwd: &str) {
    let session_dir = root.join(dir);
    fs::create_dir_all(&session_dir).unwrap();
    let raw = format!(
        concat!(
            r#"{{"type":"session","version":0,"id":"{}","createdAt":1,"cwd":"{}","#,
            r#""origin":"cli","delegationDepth":0}}"#,
            "\n"
        ),
        id, cwd
    );
    fs::write(
        session_dir.join("session.jsonl.zstd"),
        zstd::stream::encode_all(raw.as_bytes(), 1).unwrap(),
    )
    .unwrap();
}

fn write_receipt(dir: &Path, project_root: &str, workstream: &str) {
    fs::write(
        dir.join(".session-command-center-project.json"),
        format!(
            r#"{{"schema_version":1,"project_root":"{project_root}","workstream":"{workstream}"}}"#
        ),
    )
    .unwrap();
}

#[test]
fn matching_receipt_attributes_isolated_cwd_session_and_exposes_workstream() {
    let root = tempdir().unwrap();
    let cell = root.path().join("cells/deepseek-cell-1");
    fs::create_dir_all(&cell).unwrap();
    write_session(
        root.path(),
        "cells/deepseek-cell-1/session",
        "cell-1",
        "/work/cells/deepseek-cell-1",
    );
    write_receipt(&cell, "/work/delegate-to-opus", "deepseek-cell-1");

    let records = DeepSeekHarnessAdapter::new(root.path())
        .discover(&opened())
        .unwrap();
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record.locator.native_id(), "cell-1");
    assert_eq!(record.project.namespace(), "delegate-to-opus");
    assert_eq!(record.project.canonical_root(), "/work/delegate-to-opus");
    assert_eq!(record.workstream.as_deref(), Some("deepseek-cell-1"));
}

#[test]
fn foreign_receipt_fails_closed() {
    let root = tempdir().unwrap();
    let cell = root.path().join("cells/cell");
    fs::create_dir_all(&cell).unwrap();
    write_session(root.path(), "cells/cell/session", "s", "/work/cells/cell");
    write_receipt(&cell, "/work/other", "cell");

    assert!(
        DeepSeekHarnessAdapter::new(root.path())
            .discover(&opened())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn malformed_missing_field_and_wrong_version_receipts_fail_closed() {
    let root = tempdir().unwrap();
    let cell = root.path().join("cells/cell");
    fs::create_dir_all(&cell).unwrap();
    write_session(root.path(), "cells/cell/session", "s", "/work/cells/cell");

    for receipt in [
        "{not json",
        r#"{"schema_version":1,"project_root":"/work/delegate-to-opus"}"#,
        r#"{"schema_version":2,"project_root":"/work/delegate-to-opus","workstream":"cell"}"#,
    ] {
        fs::write(cell.join(".session-command-center-project.json"), receipt).unwrap();
        assert!(
            DeepSeekHarnessAdapter::new(root.path())
                .discover(&opened())
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn path_escaping_receipt_project_root_fails_closed() {
    let root = tempdir().unwrap();
    let cell = root.path().join("cells/cell");
    fs::create_dir_all(&cell).unwrap();
    write_session(root.path(), "cells/cell/session", "s", "/work/cells/cell");

    for escaping in ["/work/../work/delegate-to-opus", "../delegate-to-opus"] {
        write_receipt(&cell, escaping, "cell");
        assert!(
            DeepSeekHarnessAdapter::new(root.path())
                .discover(&opened())
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn receipt_is_consulted_up_to_the_adapter_root_inclusive_but_never_above_it() {
    let outer = tempdir().unwrap();
    let root = outer.path().join("adapter-root");
    let cell = root.join("cells/cell");
    fs::create_dir_all(&cell).unwrap();
    write_session(&root, "cells/cell/session", "s", "/work/cells/cell");

    write_receipt(outer.path(), "/work/delegate-to-opus", "outer");
    assert!(
        DeepSeekHarnessAdapter::new(&root)
            .discover(&opened())
            .unwrap()
            .is_empty()
    );

    fs::remove_file(outer.path().join(".session-command-center-project.json")).unwrap();
    write_receipt(&root, "/work/delegate-to-opus", "root-workstream");
    let records = DeepSeekHarnessAdapter::new(&root)
        .discover(&opened())
        .unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].workstream.as_deref(), Some("root-workstream"));
}

#[test]
fn nearest_receipt_decides_without_falling_back_to_higher_ancestors() {
    let root = tempdir().unwrap();
    let cell = root.path().join("cells/cell");
    fs::create_dir_all(&cell).unwrap();
    write_session(root.path(), "cells/cell/session", "s", "/work/cells/cell");

    write_receipt(root.path(), "/work/delegate-to-opus", "root-workstream");
    write_receipt(&cell, "/work/other", "cell-workstream");
    assert!(
        DeepSeekHarnessAdapter::new(root.path())
            .discover(&opened())
            .unwrap()
            .is_empty()
    );

    write_receipt(&cell, "/work/delegate-to-opus", "cell-workstream");
    write_receipt(root.path(), "/work/other", "root-workstream");
    let records = DeepSeekHarnessAdapter::new(root.path())
        .discover(&opened())
        .unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].workstream.as_deref(), Some("cell-workstream"));
}

#[test]
fn without_receipt_direct_cwd_matches_keep_workstream_none_and_isolated_cwd_is_excluded() {
    let root = tempdir().unwrap();
    write_session(
        root.path(),
        "direct/session",
        "direct",
        "/work/delegate-to-opus",
    );
    write_session(
        root.path(),
        "cells/cell/session",
        "isolated",
        "/work/cells/cell",
    );

    let records = DeepSeekHarnessAdapter::new(root.path())
        .discover(&opened())
        .unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].locator.native_id(), "direct");
    assert_eq!(records[0].workstream, None);
}

#[cfg(unix)]
#[test]
fn symlinked_session_source_is_not_attributed() {
    use std::os::unix::fs::symlink;

    // WalkDir does not follow symlinks; the seam's escape guard is defense-in-depth.
    let root = tempdir().unwrap();
    let outside = tempdir().unwrap();
    write_session(
        outside.path(),
        "escaped/session",
        "esc",
        "/work/cells/escaped",
    );
    symlink(outside.path(), root.path().join("link")).unwrap();

    assert!(
        DeepSeekHarnessAdapter::new(root.path())
            .discover(&opened())
            .unwrap()
            .is_empty()
    );
}
