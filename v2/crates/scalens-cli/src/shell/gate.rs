use super::{
    Result,
    args::{self, Args},
    disk, packet, pin,
};
use scalens_core::domain::{
    ambition::Direction,
    packet::Criterion,
    receipt::{self, GateReceipt, positive, sha256},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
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

fn is_ms_unit(unit: &str) -> bool {
    matches!(
        unit.trim().to_ascii_lowercase().as_str(),
        "ms" | "millis" | "millisecond" | "milliseconds"
    )
}

fn checked_baseline(a: &Args, c: &Criterion) -> Result<f64> {
    let baseline = a.opt("baseline").map(str::parse).transpose()?.unwrap_or(c.floor);
    if !positive(baseline) {
        return Err("baseline must be finite and positive".into());
    }
    let loosened = match c.direction {
        Direction::Lower => baseline > c.floor,
        Direction::Higher => baseline < c.floor,
    };
    if loosened {
        return Err("baseline override cannot loosen packet criterion floor".into());
    }
    Ok(baseline)
}

fn meets_floor(c: &Criterion, observed: f64) -> bool {
    match c.direction {
        Direction::Lower => observed.is_finite() && observed >= 0. && observed <= c.floor,
        Direction::Higher => observed.is_finite() && observed >= c.floor,
    }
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
    if matches!(metric, Metric::WallMs) && !is_ms_unit(&criterion.unit) {
        return Err(format!("--metric-from wall_ms requires ms unit, got {:?}", criterion.unit).into());
    }
    let baseline = checked_baseline(a, criterion)?;
    let argv = argv(a)?;
    let (pin, tool_sha256) = pin::selected(a)?;
    let (output, elapsed) = pin::execute(&pin, a, None)?;
    let exit_code = output.status.code().ok_or("gate terminated without an exit code")?;
    let wall_ms = u64::try_from(elapsed.as_nanos().div_ceil(1_000_000))?.max(1);
    let observed = metric.measure(&output, wall_ms)?;
    let quality_floor_passed = exit_code == 0 && meets_floor(criterion, observed);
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
        observed,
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

fn collect_files(root: &Path, dir: &Path, out: &mut BTreeSet<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let path = entry.path();
        if ty.is_file() {
            out.insert(path.strip_prefix(root)?.to_path_buf());
        } else if ty.is_dir() && !matches!(entry.file_name().to_str(), Some(".git" | "target")) {
            collect_files(root, &path, out)?;
        }
    }
    Ok(())
}

fn check_fixtures(before: &Path, after: &Path, mutant: Option<&Path>) -> Result<()> {
    let list = |dir: &Path| -> Result<BTreeSet<PathBuf>> {
        let mut set = BTreeSet::new();
        collect_files(dir, dir, &mut set)?;
        Ok(set)
    };
    let (bf, af) = (list(before)?, list(after)?);
    if bf.is_empty() || af.is_empty() || bf.is_disjoint(&af) {
        return Err("before-dir and after-dir must be non-empty and share at least one file".into());
    }
    if let Some(m) = mutant {
        let mf = list(m)?;
        if mf.is_empty() || mf.is_disjoint(&af) {
            return Err("mutant-dir must be non-empty and share at least one file with after-dir".into());
        }
    }
    Ok(())
}

pub fn verify_fix(a: &Args) -> Result<(Value, u8)> {
    let before = directory(a.get("before-dir")?)?;
    let after = directory(a.get("after-dir")?)?;
    let mutant = a.opt("mutant-dir").map(directory).transpose()?;
    if before == after || mutant.as_ref().is_some_and(|m| m == &before || m == &after) {
        return Err("before, after and mutant directories must be distinct".into());
    }
    check_fixtures(&before, &after, mutant.as_deref())?;
    let argv = argv(a)?;
    let (pin, tool_sha256) = pin::selected(a)?;
    let run_in = |dir: &Path| -> Result<(i32, String)> {
        let (output, _) = pin::execute(&pin, a, Some(dir))?;
        let code = output.status.code().ok_or("checker terminated without an exit code")?;
        let combined = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        Ok((code, combined))
    };
    let (before_exit, before_text) = run_in(&before)?;
    let (after_exit, _) = run_in(&after)?;
    let mutant_res = mutant.as_deref().map(run_in).transpose()?;
    let red_ok = |code: i32, text: &str| {
        code != 0 && !matches!(code, 126 | 127) && a.opt("expect-red-contains").is_none_or(|sub| text.contains(sub))
    };
    let verified = red_ok(before_exit, &before_text)
        && after_exit == 0
        && mutant_res.as_ref().is_none_or(|(code, text)| red_ok(*code, text));
    let mutant_exit = mutant_res.map(|(code, _)| code);
    let value = receipt::seal(json!({
        "version": 1, "kind": "fix_verification", "tool": a.get("tool")?, "tool_sha256": tool_sha256,
        "argv": argv, "before_exit": before_exit, "after_exit": after_exit,
        "mutant_exit": mutant_exit, "verified": verified
    }))?;
    finish(a, value, verified)
}
