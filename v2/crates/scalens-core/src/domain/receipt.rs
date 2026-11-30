use super::ambition::Direction;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn valid_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.
}

pub fn non_negative(value: f64) -> bool {
    value.is_finite() && value >= 0.
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GateReceipt {
    pub version: u32,
    pub kind: String,
    pub attempt_id: String,
    pub packet_sha256: String,
    pub criterion_id: String,
    pub input_sha256: String,
    pub tool: String,
    pub tool_sha256: String,
    pub argv: Vec<String>,
    pub exit_code: i32,
    pub wall_ms: u64,
    pub stdout_sha256: String,
    pub stderr_sha256: String,
    pub baseline: f64,
    pub observed: f64,
    pub unit: String,
    pub direction: Direction,
    pub quality_floor_passed: bool,
    pub receipt_sha256: String,
}

fn payload_hash(value: &Value) -> serde_json::Result<String> {
    Ok(sha256(&serde_json::to_vec(value)?))
}

pub fn seal(mut value: Value) -> Result<Value, String> {
    let digest = payload_hash(&value).map_err(|err| err.to_string())?;
    value
        .as_object_mut()
        .ok_or("receipt payload must be an object")?
        .insert("receipt_sha256".into(), json!(digest));
    Ok(value)
}

impl GateReceipt {
    fn payload(&self) -> Result<Value, String> {
        let mut value = serde_json::to_value(self).map_err(|err| err.to_string())?;
        value.as_object_mut().ok_or("expected gate receipt object")?.remove("receipt_sha256");
        Ok(value)
    }

    pub fn seal(&self) -> Result<Value, String> {
        seal(self.payload()?)
    }
}

pub fn verify_gate_digest(r: &GateReceipt) -> Result<(), String> {
    if r.version != 1 || r.kind != "gate_run" {
        return Err("expected version 1 gate_run receipt".into());
    }
    if r.quality_floor_passed && r.exit_code != 0 {
        return Err("inconsistent quality_floor_passed and exit_code".into());
    }
    if [
        &r.packet_sha256,
        &r.input_sha256,
        &r.tool_sha256,
        &r.stdout_sha256,
        &r.stderr_sha256,
        &r.receipt_sha256,
    ]
    .iter()
    .any(|d| !valid_digest(d))
    {
        return Err("invalid receipt digest field".into());
    }
    if payload_hash(&r.payload()?).map_err(|err| err.to_string())? != r.receipt_sha256 {
        return Err("receipt_sha256 mismatch".into());
    }
    Ok(())
}

pub fn verify_gate(r: &GateReceipt) -> Result<(), String> {
    verify_gate_digest(r)?;
    if !r.quality_floor_passed {
        return Err("quality floor failed".into());
    }
    if !positive(r.baseline) || !non_negative(r.observed) {
        return Err("receipt baseline must be positive and observed non-negative".into());
    }
    Ok(())
}
