use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    version: u32,
    tools: BTreeMap<String, Tool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub path: String,
    pub sha256: String,
}

impl Manifest {
    pub fn validate(self) -> Result<BTreeMap<String, Tool>, String> {
        if self.version != 1 {
            return Err(format!("unsupported pin manifest version {}", self.version));
        }
        if self.tools.is_empty() {
            return Err("pin manifest must declare at least one tool".into());
        }
        for (name, tool) in &self.tools {
            if name.is_empty() {
                return Err("empty pin tool name".into());
            }
            if !tool.path.starts_with('/') || tool.path.split('/').any(|part| part == "..") {
                return Err(format!(
                    "{name}: expected absolute path without '..', got {:?}",
                    tool.path
                ));
            }
            if tool.sha256.len() != 64 || !tool.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!("{name}: expected a 64-character hex SHA-256"));
            }
        }
        Ok(self.tools)
    }
}
