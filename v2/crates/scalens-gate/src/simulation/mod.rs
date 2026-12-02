pub mod faults;
pub mod replay;
pub mod schedule;
mod shadow;

use crate::{Context, Result, fixtures};
use serde_json::{Value, json};
use std::{
    fs,
    io::ErrorKind,
    path::Path,
    process::{Command, Output},
};
use tempfile::TempDir;

pub struct Sandbox {
    bin: std::path::PathBuf,
    dir: TempDir,
}

impl Sandbox {
    pub fn new(context: &Context) -> Result<Self> {
        Ok(Self {
            bin: context.bin.clone(),
            dir: tempfile::tempdir_in(context.scratch()?)?,
        })
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.bin);
        command
            .current_dir(self.path())
            .env_remove("SCALENS_CANONICAL_STATE_DIR")
            .args(args)
            .arg("--json");
        command
    }

    pub fn state_command(&self, top: &str, sub: &str, args: &[&str]) -> Command {
        let mut command = self.command(&[top, sub, "--state-dir", "state"]);
        command.args(args);
        command
    }

    fn output(output: Output, args: &[&str], code: i32) -> Result<Value> {
        if output.status.code() != Some(code) {
            return Err(format!(
                "{args:?}: expected exit {code}, got {:?}: {}",
                output.status.code(),
                String::from_utf8_lossy(&output.stderr).trim(),
            )
            .into());
        }
        if code == 2 {
            if output.stderr.is_empty() {
                return Err(format!("{args:?}: rejection lacked a diagnostic").into());
            }
            Ok(Value::Null)
        } else {
            Ok(serde_json::from_slice(&output.stdout)?)
        }
    }

    pub fn command_value(&self, args: &[&str], code: i32) -> Result<Value> {
        Self::output(self.command(args).output()?, args, code)
    }

    pub fn state(&self, top: &str, sub: &str, args: &[&str], code: i32) -> Result<Value> {
        let description = [[top, sub].as_slice(), args].concat();
        Self::output(
            self.state_command(top, sub, args).output()?,
            &description,
            code,
        )
    }

    pub fn write(&self, name: &str, bytes: &[u8]) -> Result<()> {
        let path = self.path().join(name);
        fs::create_dir_all(path.parent().ok_or("fixture without parent")?)?;
        Ok(fs::write(path, bytes)?)
    }

    pub fn json(&self, name: &str, value: &Value) -> Result<()> {
        self.write(name, &serde_json::to_vec(value)?)
    }

    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        match fs::read(self.path().join(name)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    pub fn read_json(&self, name: &str) -> Result<Value> {
        self.read(name)?
            .map_or(Ok(Value::Null), |bytes| Ok(serde_json::from_slice(&bytes)?))
    }

    pub fn ledger(&self) -> Result<Vec<Value>> {
        self.read("state/events.jsonl")?
            .map_or(Ok(Vec::new()), |bytes| {
                std::str::from_utf8(&bytes)?
                    .lines()
                    .map(|line| Ok(serde_json::from_str(line)?))
                    .collect()
            })
    }

    pub fn start(&self, id: &str, code: i32) -> Result<Value> {
        self.json(id, &fixtures::packet(id))?;
        self.state(
            "attempt",
            "start",
            &["--packet", id, "--project", "alpha"],
            code,
        )
    }

    pub fn receipt(&self, id: &str, started: &Value) -> Result<Value> {
        let sealed = fixtures::seal(fixtures::receipt(id, crate::at(started, "/packet_sha256")));
        self.json("receipt", &sealed)?;
        Ok(sealed)
    }

    pub fn finish(&self, id: &str, receipt: bool, code: i32) -> Result<Value> {
        let args = ["--attempt-id", id, "--outcome", "verified"];
        let extra = if receipt {
            &["--receipt", "receipt"][..]
        } else {
            &[]
        };
        self.state(
            "attempt",
            "finish",
            &[args.as_slice(), extra].concat(),
            code,
        )
    }

    pub fn emit(&self, id: &str, project: &str, code: i32) -> Result<Value> {
        self.state("inbox", "emit", &emit_args(id, project), code)
    }
}

pub fn emit_args<'a>(id: &'a str, project: &'a str) -> [&'a str; 13] {
    [
        "--project",
        project,
        "--model",
        "sol",
        "--effort",
        "high",
        "--role",
        "author",
        "--outcome",
        "verified",
        "--incident-id",
        id,
        "--record-ledger",
    ]
}

pub fn require(condition: bool, diagnostic: impl FnOnce() -> Value) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(diagnostic().to_string().into())
    }
}

pub fn equal(actual: &Value, expected: &Value, field: &str) -> Result<()> {
    require(
        actual == expected,
        || json!({"field":field,"expected":expected,"actual":actual}),
    )
}

// SplitMix64 keeps schedule ordering stable across rand crate upgrades.
pub struct Scheduler(pub u64);

impl Scheduler {
    pub fn next(&mut self, range: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        (z ^ (z >> 31)) % range
    }
}
