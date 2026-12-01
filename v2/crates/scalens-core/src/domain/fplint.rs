use super::types::LogDigest;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Status {
    Pass,
    Fail,
    Error,
    NotRun,
    NotApplicable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawFplintScope", into = "RawFplintScope")]
pub enum FplintScope {
    Pass(Pass),
    Fail(Fail),
    Error(ScanError),
    NotRun(Skipped),
    NotApplicable(Skipped),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawFplintScope {
    status: Status,
    exit_code: Option<i32>,
    findings_count: Option<u32>,
    findings_by_rule: Option<BTreeMap<String, u32>>,
    receipt_ref: Option<String>,
    log_sha256: Option<LogDigest>,
    reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pass(RawFplintScope);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fail(RawFplintScope);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanError(RawFplintScope);
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped(RawFplintScope);

impl FplintScope {
    pub fn passed(&self) -> Option<bool> {
        match self {
            Self::Pass(_) => Some(true),
            Self::Fail(_) => Some(false),
            Self::Error(_) | Self::NotRun(_) | Self::NotApplicable(_) => None,
        }
    }
}

impl TryFrom<RawFplintScope> for FplintScope {
    type Error = String;
    fn try_from(s: RawFplintScope) -> Result<Self, String> {
        let non_empty = |s: &Option<String>| s.as_deref().is_some_and(|text| !text.trim().is_empty());
        let has_receipt = non_empty(&s.receipt_ref) && s.log_sha256.is_some();
        let uncounted = s.findings_count.is_none() && s.findings_by_rule.is_none();
        let explained = uncounted && non_empty(&s.reason);
        let skipped = explained && s.exit_code.is_none() && s.receipt_ref.is_none() && s.log_sha256.is_none();
        match s.status {
            Status::Pass
                if s.exit_code == Some(0)
                    && has_receipt
                    && s.findings_count == Some(0)
                    && s.findings_by_rule.as_ref().is_some_and(BTreeMap::is_empty) =>
            {
                Ok(Self::Pass(Pass(s)))
            }
            Status::Fail
                if s.exit_code == Some(1)
                    && has_receipt
                    && (uncounted
                        || s.findings_count.is_some()
                            && s.findings_by_rule
                                .as_ref()
                                .and_then(|m| m.values().copied().try_fold(0u32, u32::checked_add))
                                == s.findings_count) =>
            {
                Ok(Self::Fail(Fail(s)))
            }
            Status::Error if explained => Ok(Self::Error(ScanError(s))),
            Status::NotRun if skipped => Ok(Self::NotRun(Skipped(s))),
            Status::NotApplicable if skipped => Ok(Self::NotApplicable(Skipped(s))),
            Status::Pass | Status::Fail | Status::Error | Status::NotRun | Status::NotApplicable => {
                Err(format!("invalid fplint scope for status {:?}", s.status))
            }
        }
    }
}

impl From<FplintScope> for RawFplintScope {
    fn from(scope: FplintScope) -> Self {
        match scope {
            FplintScope::Pass(Pass(raw)) | FplintScope::Fail(Fail(raw)) | FplintScope::Error(ScanError(raw)) => raw,
            FplintScope::NotRun(Skipped(raw)) => Self { status: Status::NotRun, ..raw },
            FplintScope::NotApplicable(Skipped(raw)) => Self { status: Status::NotApplicable, ..raw },
        }
    }
}
