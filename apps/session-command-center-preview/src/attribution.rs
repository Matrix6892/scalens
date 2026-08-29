//! Trusted-parent project attribution for isolated Worker cells.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tempfile::NamedTempFile;
use thiserror::Error;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct AttributionError(String);

fn error(message: impl Into<String>) -> AttributionError {
    AttributionError(message.into())
}

#[derive(Debug, Serialize)]
struct ProjectAttribution<'a> {
    schema_version: u8,
    project_root: &'a str,
    workstream: &'a str,
}

pub fn write_project_attribution(
    workspace: &Path,
    receipt_directory: Option<&Path>,
    project_root: Option<&Path>,
) -> Result<Option<PathBuf>, AttributionError> {
    let workspace = real_directory(workspace, "workspace")?;
    let Some(project_root) = project_root else {
        return Ok(None);
    };
    let project_root = real_directory(project_root, "project root")?;
    let receipt_directory =
        real_directory(receipt_directory.unwrap_or(&workspace), "receipt directory")?;
    let workstream = workspace
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty() && !value.chars().any(char::is_control))
        .ok_or_else(|| {
            error("workspace name must be non-empty UTF-8 without control characters")
        })?;
    let project_text = project_root
        .to_str()
        .filter(|value| !value.chars().any(char::is_control))
        .ok_or_else(|| error("project root must be UTF-8 without control characters"))?;
    let destination = receipt_directory.join(".session-command-center-project.json");
    let mut temporary = NamedTempFile::new_in(&receipt_directory)
        .map_err(|cause| error(format!("cannot create attribution temp file: {cause}")))?;
    temporary
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|cause| error(format!("cannot secure attribution receipt: {cause}")))?;
    serde_json::to_writer(
        &mut temporary,
        &ProjectAttribution {
            schema_version: 1,
            project_root: project_text,
            workstream,
        },
    )
    .map_err(|cause| error(format!("cannot encode attribution receipt: {cause}")))?;
    use std::io::Write;
    temporary
        .write_all(b"\n")
        .and_then(|()| temporary.flush())
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|cause| error(format!("cannot persist attribution receipt: {cause}")))?;
    temporary
        .persist(&destination)
        .map_err(|cause| error(format!("cannot replace attribution receipt: {cause}")))?;
    Ok(Some(destination))
}

fn real_directory(path: &Path, label: &str) -> Result<PathBuf, AttributionError> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(error(format!(
            "{label} must be a real non-symlink directory"
        )));
    }
    let path = path
        .canonicalize()
        .map_err(|cause| error(format!("{label} does not exist: {cause}")))?;
    if !path.is_dir() {
        return Err(error(format!("{label} must be a directory")));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::symlink;
    use std::sync::Arc;
    use std::thread;
    use tempfile::tempdir;

    #[test]
    fn writes_exact_project_attribution_outside_worker_workspace() {
        let root = tempdir().unwrap();
        let workspace = root.path().join("cell-one");
        let control = root.path().join("control");
        let project = root.path().join("project");
        fs::create_dir(&workspace).unwrap();
        fs::create_dir(&control).unwrap();
        fs::create_dir(&project).unwrap();
        let receipt = write_project_attribution(&workspace, Some(&control), Some(&project))
            .unwrap()
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&fs::read(receipt).unwrap()).unwrap();
        assert_eq!(
            value,
            json!({
                "schema_version": 1,
                "project_root": project.canonicalize().unwrap(),
                "workstream": "cell-one",
            })
        );
        assert!(
            !workspace
                .join(".session-command-center-project.json")
                .exists()
        );
    }

    #[test]
    fn omitted_project_root_has_no_effect() {
        let root = tempdir().unwrap();
        assert_eq!(
            write_project_attribution(root.path(), None, None).unwrap(),
            None
        );
    }

    #[test]
    fn symlinked_receipt_directory_is_rejected() {
        let root = tempdir().unwrap();
        let workspace = root.path().join("cell");
        let project = root.path().join("project");
        let real_control = root.path().join("real-control");
        let linked_control = root.path().join("linked-control");
        fs::create_dir(&workspace).unwrap();
        fs::create_dir(&project).unwrap();
        fs::create_dir(&real_control).unwrap();
        symlink(&real_control, &linked_control).unwrap();

        let error = write_project_attribution(&workspace, Some(&linked_control), Some(&project))
            .unwrap_err();
        assert!(error.to_string().contains("real non-symlink directory"));
    }

    #[test]
    fn control_characters_in_workstream_are_rejected() {
        let root = tempdir().unwrap();
        let workspace = root.path().join("cell\nunsafe");
        let project = root.path().join("project");
        fs::create_dir(&workspace).unwrap();
        fs::create_dir(&project).unwrap();

        let error = write_project_attribution(&workspace, None, Some(&project)).unwrap_err();
        assert!(error.to_string().contains("without control characters"));
    }

    #[test]
    fn concurrent_rewrites_leave_one_complete_receipt() {
        let root = tempdir().unwrap();
        let workspace = Arc::new(root.path().join("atomic"));
        let project = Arc::new(root.path().join("project"));
        fs::create_dir(workspace.as_ref()).unwrap();
        fs::create_dir(project.as_ref()).unwrap();

        let writers = (0..4)
            .map(|_| {
                let workspace = Arc::clone(&workspace);
                let project = Arc::clone(&project);
                thread::spawn(move || {
                    for _ in 0..25 {
                        write_project_attribution(&workspace, None, Some(&project)).unwrap();
                    }
                })
            })
            .collect::<Vec<_>>();
        for writer in writers {
            writer.join().unwrap();
        }

        let receipt = workspace.join(".session-command-center-project.json");
        let value: serde_json::Value = serde_json::from_slice(&fs::read(receipt).unwrap()).unwrap();
        assert_eq!(value["workstream"], "atomic");
        assert_eq!(
            fs::read_dir(workspace.as_ref())
                .unwrap()
                .filter_map(Result::ok)
                .count(),
            1
        );
    }
}
