use super::{Sandbox, emit_args, equal, require};
use crate::{Context, Result, fixtures};
use crate::{at, set_field};
use serde_json::json;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    process::Stdio,
};

const WAL: &str = "state/attempts/.finish.json.pending";
const ATTEMPT: &str = "state/attempts/a.json";
const LEDGER: &str = "state/events.jsonl";

fn verify_rejected(output: std::process::Output, file: &str, operation: &str) -> Result<()> {
    require(
        output.status.code() == Some(2) && !output.stderr.is_empty(),
        || json!({"file":file,"operation":operation,"expected_exit":2,"actual_exit":output.status.code()}),
    )
}

#[allow(
    clippy::too_many_lines,
    reason = "injection, rejection, and unchanged-file assertions form one transaction"
)]
pub fn corruption(context: &Context, file: &str, truncate: bool) -> Result<()> {
    let s = Sandbox::new(context)?;
    let started = s.start("a", 0)?;
    let receipt = s.receipt("a", &started)?;
    let clean = match file {
        "receipt" => serde_json::to_vec(&receipt)?,
        ATTEMPT => s.read(ATTEMPT)?.ok_or("missing record")?,
        _ => {
            let done = s.finish("a", true, 0)?;
            if file == WAL {
                let row = s.ledger()?.pop().ok_or("missing finish event")?;
                s.json(ATTEMPT, &started)?;
                fs::remove_file(s.path().join(LEDGER))?;
                serde_json::to_vec(&json!([done, row, 0]))?
            } else {
                s.read(LEDGER)?.ok_or("missing ledger")?
            }
        }
    };
    let mut damaged = clean.clone();
    let offset = if truncate {
        damaged.truncate(clean.len() / 2);
        damaged.len()
    } else if file == "receipt" {
        let key = b"\"wall_ms\":25";
        let end = damaged
            .windows(key.len())
            .position(|x| x == key)
            .ok_or("missing wall_ms")?
            + key.len()
            - 1;
        *damaged.get_mut(end).ok_or("missing metric byte")? = b'6';
        end
    } else if file == WAL {
        let key = b"alpha";
        let index = damaged
            .windows(key.len())
            .position(|x| x == key)
            .ok_or("missing project")?;
        *damaged.get_mut(index).ok_or("missing project byte")? = b'A';
        index
    } else if file == ATTEMPT {
        let key = b"\"attempt_id\":\"a\"";
        let end = damaged
            .windows(key.len())
            .position(|x| x == key)
            .ok_or("missing attempt_id")?
            + key.len()
            - 2;
        *damaged.get_mut(end).ok_or("missing attempt_id byte")? = b'A';
        end
    } else {
        let key = b"\"role\":\"author\"";
        let end = damaged
            .windows(key.len())
            .position(|x| x == key)
            .ok_or("missing role")?
            + 8;
        *damaged.get_mut(end).ok_or("missing role byte")? = b'A';
        end
    };
    s.write(file, &damaged)?;
    let watched = [ATTEMPT, WAL, LEDGER, "receipt"];
    let before = watched
        .iter()
        .map(|name| s.read(name))
        .collect::<Result<Vec<_>>>()?;
    let mut command = match file {
        ATTEMPT => s.state_command("attempt", "status", &["--attempt-id", "a"]),
        "receipt" => s.state_command(
            "attempt",
            "finish",
            &[
                "--attempt-id",
                "a",
                "--outcome",
                "verified",
                "--receipt",
                "receipt",
            ],
        ),
        _ => s.state_command("memory", "query", &[]),
    };
    let after = command.output()?;
    require(
        after.status.code() == Some(2) && !after.stderr.is_empty(),
        || {
            json!({"file":file,"fault":if truncate {"truncate"} else {"single_byte"},
            "byte_offset":offset,"original_byte":clean.get(offset),"injected_byte":damaged.get(offset),
            "expected_exit":2,"actual_exit":after.status.code()})
        },
    )?;
    let after = watched
        .iter()
        .map(|name| s.read(name))
        .collect::<Result<Vec<_>>>()?;
    require(
        before == after,
        || json!({"file":file,"expected":"rejection without journal changes"}),
    )
}

#[allow(
    clippy::too_many_lines,
    reason = "the isolated substitution and target integrity check share one fixture"
)]
pub fn symlink_state(context: &Context, kind: u8) -> Result<()> {
    let s = Sandbox::new(context)?;
    s.start("a", 0)?;
    s.state(
        "memory",
        "record",
        &[
            "--project",
            "alpha",
            "--model",
            "sol",
            "--effort",
            "high",
            "--role",
            "author",
            "--outcome",
            "verified",
        ],
        0,
    )?;
    let (name, args) = match kind {
        0 => (ATTEMPT, &["attempt", "status", "--state-dir", "state"][..]),
        1 => (LEDGER, &["memory", "query", "--state-dir", "state"][..]),
        2 => ("state", &["memory", "query", "--state-dir", "state"][..]),
        _ => (
            "report",
            &[
                "report",
                "synthesize",
                "--state-dir",
                "state",
                "--out",
                "report",
            ][..],
        ),
    };
    let target = s.path().join("original");
    if kind == 3 {
        s.write("original", b"untouched")?;
    } else {
        fs::rename(s.path().join(name), &target)?;
    }
    let bytes = if kind == 2 {
        None
    } else {
        Some(fs::read(&target)?)
    };
    symlink(&target, s.path().join(name))?;
    verify_rejected(
        s.command(args).output()?,
        name,
        args.first().ok_or("missing scenario command")?,
    )?;
    if let Some(bytes) = bytes {
        require(
            fs::read(target)? == bytes,
            || json!({"symlink_target_changed":name}),
        )?;
    }
    Ok(())
}

struct RestoreMode(std::path::PathBuf, fs::Permissions);

impl Drop for RestoreMode {
    fn drop(&mut self) {
        drop(fs::set_permissions(&self.0, self.1.clone()));
    }
}

pub fn permissions(context: &Context, directory: bool) -> Result<()> {
    let s = Sandbox::new(context)?;
    let args = [
        "--project",
        "alpha",
        "--model",
        "sol",
        "--effort",
        "high",
        "--role",
        "author",
        "--outcome",
        "verified",
    ];
    s.state("memory", "record", &args, 0)?;
    let path = s.path().join(if directory { "state" } else { LEDGER });
    let guard = RestoreMode(path.clone(), fs::metadata(&path)?.permissions());
    let before = s.ledger()?;
    let mode = if directory { 0o500 } else { 0o400 };
    fs::set_permissions(&path, fs::Permissions::from_mode(mode))?;
    let output = s.state_command("memory", "record", &args).output()?;
    if directory {
        verify_rejected(output, "state", "memory record")?;
        require(
            s.ledger()? == before,
            || json!({"ledger":"changed during failed commit"}),
        )?;
    } else {
        // Atomic replacement on Unix is controlled by the parent directory mode.
        require(
            output.status.success() && fs::metadata(&path)?.permissions().mode() & 0o777 == mode,
            || json!({"file":LEDGER,"exit":output.status.code(),"expected_mode":"0400"}),
        )?;
        let after = s.ledger()?;
        require(
            after == [before.clone(), before].concat(),
            || json!({"file":LEDGER,"expected_rows":2,"actual":after}),
        )?;
    }
    drop(guard);
    Ok(())
}

pub fn reverse_clock(context: &Context) -> Result<()> {
    let s = Sandbox::new(context)?;
    let mut started = s.start("a", 0)?;
    set_field(&mut started, "started_unix_ms", json!(u64::MAX));
    s.json(ATTEMPT, &started)?;
    s.receipt("a", &started)?;
    let done = s.finish("a", true, 0)?;
    require(
        at(&done, "/finished_unix_ms")
            .as_u64()
            .is_some_and(|end| end < u64::MAX),
        || json!({"expected":"reverse clock fixture"}),
    )?;
    equal(
        at(&done, "/wall_secs"),
        &json!(0.0),
        "reverse clock wall time",
    )?;
    equal(
        at(
            s.ledger()?.first().ok_or("missing finish event")?,
            "/wall_secs",
        ),
        &json!(0.0),
        "reverse clock ledger wall time",
    )
}

#[allow(
    clippy::too_many_lines,
    reason = "schedule four children, wait for all of them, then compare durable state"
)]
pub fn race(context: &Context, inbox: bool) -> Result<()> {
    let s = Sandbox::new(context)?;
    let mut children = Vec::new();
    s.json("a", &fixtures::packet("a"))?;
    let mut spawn_error = None;
    for _ in 0..4 {
        let mut command = if inbox {
            s.state_command("inbox", "emit", &emit_args("same", "alpha"))
        } else {
            s.state_command("attempt", "start", &["--packet", "a", "--project", "alpha"])
        };
        match command.stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(child) => children.push(child),
            Err(error) => {
                spawn_error = Some(error);
                break;
            }
        }
    }
    let mut codes = Vec::new();
    for mut child in children {
        codes.push(child.wait()?.code());
    }
    if let Some(error) = spawn_error {
        return Err(error.into());
    }
    codes.sort_unstable();
    let expected = if inbox {
        [Some(0); 4]
    } else {
        [Some(0), Some(2), Some(2), Some(2)]
    };
    require(
        codes == expected,
        || json!({"expected":expected,"actual":codes}),
    )?;
    if inbox {
        equal(&json!(s.ledger()?.len()), &json!(1), "racing inbox ledger")?;
        let listed = s.state("inbox", "list", &[], 0)?;
        equal(
            at(&listed, "/pending_count"),
            &json!(1),
            "racing pending incidents",
        )
    } else {
        let status = s.state("attempt", "status", &[], 0)?;
        equal(
            &json!(at(&status, "/attempts").as_array().map(Vec::len)),
            &json!(1),
            "racing attempt records",
        )
    }
}

pub fn corruptible() -> [&'static str; 4] {
    [LEDGER, ATTEMPT, WAL, "receipt"]
}
