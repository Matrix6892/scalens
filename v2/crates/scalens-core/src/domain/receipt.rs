use super::{
    ambition::Direction,
    types::{AttemptId, InputDigest, LogDigest, Millis, PacketDigest, PositiveFinite, ReceiptDigest, ToolDigest},
};
use serde::{Deserialize, Serialize};
use std::ops::Deref;

pub fn sha256(bytes: &[u8]) -> String {
    LogDigest::hash(bytes).into()
}

// Field order is the sorted-key JSON order used by existing receipt hashes.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UnsealedGateReceipt {
    pub argv: Vec<String>,
    pub attempt_id: AttemptId,
    pub baseline: PositiveFinite,
    pub criterion_id: String,
    pub direction: Direction,
    pub exit_code: i32,
    pub input_sha256: InputDigest,
    pub kind: String,
    pub observed: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_sha256: Option<LogDigest>,
    pub packet_sha256: PacketDigest,
    pub quality_floor_passed: bool,
    pub stderr_sha256: LogDigest,
    pub stdout_sha256: LogDigest,
    pub tool: String,
    pub tool_sha256: ToolDigest,
    pub unit: String,
    pub version: u32,
    pub wall_ms: Millis,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RawGateReceipt {
    #[serde(flatten)]
    payload: UnsealedGateReceipt,
    #[serde(deserialize_with = "canonical_digest")]
    receipt_sha256: ReceiptDigest,
}

fn canonical_digest<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ReceiptDigest, D::Error> {
    use serde::de::Error;
    let text = String::deserialize(d)?;
    let digest: ReceiptDigest = text.parse().map_err(D::Error::custom)?;
    if digest.as_str() != text {
        return Err(D::Error::custom("expected canonical receipt_sha256"));
    }
    Ok(digest)
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(try_from = "RawGateReceipt", into = "RawGateReceipt")]
pub struct GateReceipt(RawGateReceipt);

impl UnsealedGateReceipt {
    pub fn seal(self) -> Result<GateReceipt, String> {
        if self.version != 1 || self.kind != "gate_run" {
            return Err("expected version 1 gate_run receipt".into());
        }
        if [&self.criterion_id, &self.unit, &self.tool].iter().any(|label| label.trim().is_empty()) {
            return Err("receipt requires a nonempty criterion_id, unit and tool".into());
        }
        if self.quality_floor_passed && self.exit_code != 0 {
            return Err("inconsistent quality_floor_passed and exit_code".into());
        }
        if !self.observed.is_finite() || self.quality_floor_passed && self.observed < 0. {
            return Err("invalid observed metric".into());
        }
        let bytes = serde_json::to_vec(&self).map_err(|err| err.to_string())?;
        Ok(GateReceipt(RawGateReceipt { payload: self, receipt_sha256: ReceiptDigest::hash(&bytes) }))
    }
}

impl TryFrom<RawGateReceipt> for GateReceipt {
    type Error = String;
    fn try_from(raw: RawGateReceipt) -> Result<Self, String> {
        let sealed = raw.payload.seal()?;
        if sealed.0.receipt_sha256 != raw.receipt_sha256 {
            return Err("receipt_sha256 mismatch".into());
        }
        Ok(sealed)
    }
}

impl From<GateReceipt> for RawGateReceipt {
    fn from(receipt: GateReceipt) -> Self {
        receipt.0
    }
}

impl Deref for GateReceipt {
    type Target = UnsealedGateReceipt;
    fn deref(&self) -> &Self::Target {
        &self.0.payload
    }
}

/// ```compile_fail
/// use scalens_core::domain::receipt::{GateReceipt, VerifiedGateReceipt};
/// fn forge(receipt: GateReceipt) -> VerifiedGateReceipt { VerifiedGateReceipt(receipt) }
/// ```
pub struct VerifiedGateReceipt(GateReceipt);

impl VerifiedGateReceipt {
    pub(super) fn receipt(&self) -> &GateReceipt {
        &self.0
    }
    pub(super) fn into_parts(self) -> (UnsealedGateReceipt, ReceiptDigest) {
        let RawGateReceipt { payload, receipt_sha256 } = self.0.into();
        (payload, receipt_sha256)
    }
}

impl GateReceipt {
    pub fn digest(&self) -> &ReceiptDigest {
        &self.0.receipt_sha256
    }

    pub fn verify_floor(self) -> Result<VerifiedGateReceipt, String> {
        if !self.quality_floor_passed {
            return Err("quality floor failed".into());
        }
        Ok(VerifiedGateReceipt(self))
    }
}

pub fn verify_fix(before: (i32, &str), after: i32, mutant: Option<(i32, &str)>, expected: Option<&str>) -> bool {
    let red = |(code, text): (i32, &str)| {
        code != 0 && !matches!(code, 126 | 127) && expected.is_none_or(|part| text.contains(part))
    };
    after == 0 && red(before) && mutant.is_none_or(red)
}
