use super::{
    Result,
    args::{self, Args},
    disk, packet, pin,
};
use scalens_core::domain::receipt::{self, GateReceipt, positive, sha256};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
};

enum Metric {
    WallMs,
    Json(String),
}

impl Metric {
    fn parse(raw: &str) -> Result<Self> {
        if raw == "wall_ms" {
            return Ok(Self::WallMs);
        }
        if let Some(ptr) = raw.strip_prefix("json:")
            && (ptr.is_empty() || ptr.starts_with('/'))
            && ptr.split('~').skip(1).all(|part| part.starts_with(['0', '1']))
        {
            return Ok(Self::Json(ptr.to_owned()));
        }
        Err("expected --metric-from wall_ms or json:/pointer".into())
    }

    fn measure(&self, output: &Output, wall_ms: u64) -> Result<f64> {
        match self {
            Self::WallMs => Ok(f64::from(u32::try_from(wall_ms)?)),
            Self::Json(ptr) => {
                let metric = serde_json::from_slice::<Value>(&output.stdout)
                    .ok()
                    .and_then(|doc| doc.pointer(ptr).and_then(Value::as_f64))
                    .filter(|value| value.is_finite());
                match metric {
                    Some(value) => Ok(value),
                    None if !output.status.success() => Ok(0.),
                    None => Err(format!("stdout has no finite number at {ptr:?}").into()),
                }
            }
        }
    }
}

fn argv(a: &Args) -> Result<Vec<String>> {
    a.forwarded.iter().cloned().map(args::text).collect()
}

fn finish(a: &Args, value: Value, passed: bool) -> Result<(Value, u8)> {
    if let Some(out) = a.opt("out") {
        let path = Path::new(out);
        disk::reject_symlinks(path)?;
        disk::replace(path, &serde_json::to_vec_pretty(&value)?)?;
    }
    Ok((value, u8::from(!passed)))
}

pub fn run(a: &Args) -> Result<(Value, u8)> {
    let (packet, packet_sha256, _) = packet::load(a.get("packet")?)?;
    let tool = a.get("tool")?;
    let id = a.get("criterion")?;
    let criterion = packet
        .criteria
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("unknown criterion {id:?}"))?;
    if criterion.gate_tool != tool {
        return Err(format!("criterion {id:?} does not authorize tool {tool:?}").into());
    }
    let metric = Metric::parse(a.opt("metric-from").unwrap_or("wall_ms"))?;
    let baseline = a.opt("baseline").map(str::parse).transpose()?.unwrap_or(criterion.floor);
    if !positive(baseline) {
        return Err("baseline must be finite and positive".into());
    }
    let argv = argv(a)?;
    let (pin, tool_sha256) = pin::selected(a)?;
    let (output, elapsed) = pin::execute(&pin, a, None)?;
    let exit_code = output.status.code().ok_or("gate terminated without an exit code")?;
    let wall_ms = u64::try_from(elapsed.as_nanos().div_ceil(1_000_000))?.max(1);
    let quality_floor_passed = exit_code == 0;
    let receipt = GateReceipt {
        version: 1,
        kind: "gate_run".into(),
        attempt_id: packet.attempt_id,
        packet_sha256,
        criterion_id: id.into(),
        input_sha256: packet.input_sha256,
        tool: tool.into(),
        tool_sha256,
        argv,
        exit_code,
        wall_ms,
        stdout_sha256: sha256(&output.stdout),
        stderr_sha256: sha256(&output.stderr),
        baseline,
        observed: metric.measure(&output, wall_ms)?,
        unit: criterion.unit.clone(),
        direction: criterion.direction.clone(),
        quality_floor_passed,
        receipt_sha256: String::new(),
    };
    finish(a, receipt.seal()?, quality_floor_passed)
}

fn directory(raw: &str) -> Result<PathBuf> {
    let path = Path::new(raw);
    disk::reject_symlinks(path)?;
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(format!("expected a directory at {raw:?}").into());
    }
    Ok(path.canonicalize()?)
}

pub fn verify_fix(a: &Args) -> Result<(Value, u8)> {
    let before = directory(a.get("before-dir")?)?;
    let after = directory(a.get("after-dir")?)?;
    let mutant = a.opt("mutant-dir").map(directory).transpose()?;
    if before == after || mutant.as_ref().is_some_and(|m| m == &before || m == &after) {
        return Err("before, after and mutant directories must be distinct".into());
    }
    let argv = argv(a)?;
    let (pin, tool_sha256) = pin::selected(a)?;
    let exit = |dir: &Path| -> Result<i32> {
        let (output, _) = pin::execute(&pin, a, Some(dir))?;
        Ok(output.status.code().ok_or("checker terminated without an exit code")?)
    };
    let before_exit = exit(&before)?;
    let after_exit = exit(&after)?;
    let mutant_exit = mutant.as_deref().map(exit).transpose()?;
    let verified = before_exit != 0 && after_exit == 0 && mutant_exit.is_none_or(|code| code != 0);
    let value = receipt::seal(json!({
        "version": 1, "kind": "fix_verification", "tool": a.get("tool")?, "tool_sha256": tool_sha256,
        "argv": argv, "before_exit": before_exit, "after_exit": after_exit,
        "mutant_exit": mutant_exit, "verified": verified
    }))?;
    finish(a, value, verified)
}
