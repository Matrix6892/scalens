use serde_json::Value;
use std::{path::Path, process::{Command, Output}};
pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn cli(dir: &Path, args: &[&str], expected: i32) -> Result<Value> {
    json_output(run(command(dir).args(args).arg("--json"), args, expected)?, expected)
}
pub fn command(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scalens-v2"));
    command.current_dir(dir);
    command
}
pub fn run(command: &mut Command, args: &[&str], expected: i32) -> Result<Output> {
    let out = command.output()?;
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{args:?}: {} {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    Ok(out)
}
pub fn json_output(out: Output, expected: i32) -> Result<Value> {
    if expected == 2 {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}
