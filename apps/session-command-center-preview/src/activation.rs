//! Local activation for the two repository-backed Codex skills.
//!
//! Activation is deliberately conservative: it creates only missing symlinks,
//! verifies every target before changing any of them, and never replaces an
//! occupied path.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use serde::Serialize;
use thiserror::Error;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActivationMode {
    Check,
    Apply,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActivationRequest {
    pub repository_root: PathBuf,
    pub codex_root: PathBuf,
    pub mode: ActivationMode,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ActivatedSkill {
    pub name: &'static str,
    pub source: PathBuf,
    pub target: PathBuf,
    pub created: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ActivationReport {
    pub schema_version: u8,
    pub mode: &'static str,
    pub skills: Vec<ActivatedSkill>,
}

#[derive(Debug, Error)]
pub enum ActivationError {
    #[error("activation source is unavailable: {0}")]
    MissingSource(PathBuf),
    #[error("activation target is absent: {0}")]
    MissingTarget(PathBuf),
    #[error("activation target is occupied and was not changed: {0}")]
    OccupiedTarget(PathBuf),
    #[error("activation target is a broken symlink: {0}")]
    BrokenSymlink(PathBuf),
    #[error("activation target points to {actual}, expected {expected}")]
    WrongTarget { actual: PathBuf, expected: PathBuf },
    #[error("cannot inspect or update activation path {path}: {cause}")]
    Io {
        path: PathBuf,
        #[source]
        cause: std::io::Error,
    },
}

struct SkillPath {
    name: &'static str,
    source: PathBuf,
    target: PathBuf,
}

enum TargetState {
    Active,
    Missing,
}

pub fn activate(request: &ActivationRequest) -> Result<ActivationReport, ActivationError> {
    let skills = skill_paths(request);
    let mut resolved = Vec::with_capacity(skills.len());

    // Resolve every source and target before creating anything. This prevents
    // one occupied target from leaving a partially applied activation.
    for skill in skills {
        let source = canonical_source(&skill.source)?;
        let state = target_state(&skill.target, &source)?;
        if request.mode == ActivationMode::Check && matches!(state, TargetState::Missing) {
            return Err(ActivationError::MissingTarget(skill.target));
        }
        resolved.push((skill.name, source, skill.target, state));
    }

    let mut report = Vec::with_capacity(resolved.len());
    for (name, source, target, state) in resolved {
        let created =
            if request.mode == ActivationMode::Apply && matches!(state, TargetState::Missing) {
                let parent = target
                    .parent()
                    .ok_or_else(|| ActivationError::OccupiedTarget(target.clone()))?;
                fs::create_dir_all(parent).map_err(|cause| io_error(parent, cause))?;
                symlink(&source, &target).map_err(|cause| io_error(&target, cause))?;
                match target_state(&target, &source)? {
                    TargetState::Active => true,
                    TargetState::Missing => return Err(ActivationError::MissingTarget(target)),
                }
            } else {
                false
            };
        report.push(ActivatedSkill {
            name,
            source,
            target,
            created,
        });
    }

    Ok(ActivationReport {
        schema_version: 1,
        mode: match request.mode {
            ActivationMode::Check => "check",
            ActivationMode::Apply => "apply",
        },
        skills: report,
    })
}

fn skill_paths(request: &ActivationRequest) -> [SkillPath; 2] {
    [
        SkillPath {
            name: "orchestrate-deepseek-harness",
            source: request
                .repository_root
                .join("plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness"),
            target: request
                .codex_root
                .join("skills/orchestrate-deepseek-harness"),
        },
        SkillPath {
            name: "delegate-to-opus",
            source: request.repository_root.join("src/delegate-to-opus"),
            target: request.codex_root.join("skills/delegate-to-opus"),
        },
    ]
}

fn canonical_source(path: &Path) -> Result<PathBuf, ActivationError> {
    if !path.is_dir() {
        return Err(ActivationError::MissingSource(path.to_path_buf()));
    }
    path.canonicalize().map_err(|cause| io_error(path, cause))
}

fn target_state(target: &Path, expected: &Path) -> Result<TargetState, ActivationError> {
    match fs::symlink_metadata(target) {
        Ok(metadata) if !metadata.file_type().is_symlink() => {
            Err(ActivationError::OccupiedTarget(target.to_path_buf()))
        }
        Ok(_) => match target.canonicalize() {
            Ok(actual) if actual == expected => Ok(TargetState::Active),
            Ok(actual) => Err(ActivationError::WrongTarget {
                actual,
                expected: expected.to_path_buf(),
            }),
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {
                Err(ActivationError::BrokenSymlink(target.to_path_buf()))
            }
            Err(cause) => Err(io_error(target, cause)),
        },
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(TargetState::Missing),
        Err(cause) => Err(io_error(target, cause)),
    }
}

fn io_error(path: &Path, cause: std::io::Error) -> ActivationError {
    ActivationError::Io {
        path: path.to_path_buf(),
        cause,
    }
}
