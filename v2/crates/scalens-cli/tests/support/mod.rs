use serde_json::Value;
use std::{path::Path, process::Command};
pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn cli(dir: &Path, args: &[&str], expected: i32) -> Result<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_scalens-v2"))
        .current_dir(dir)
        .args(args)
        .arg("--json")
        .output()?;
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{args:?}: {} {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    if expected == 2 {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}
