use super::types::ToolDigest;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(try_from = "RawManifest")]
pub struct Manifest(BTreeMap<String, Tool>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    version: u32,
    tools: BTreeMap<String, Tool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub path: String,
    pub sha256: ToolDigest,
}

impl TryFrom<RawManifest> for Manifest {
    type Error = String;
    fn try_from(raw: RawManifest) -> Result<Self, String> {
        if raw.version != 1 {
            return Err(format!("unsupported pin manifest version {}", raw.version));
        }
        if raw.tools.is_empty() {
            return Err("pin manifest must declare at least one tool".into());
        }
        for (name, tool) in &raw.tools {
            if name.is_empty() {
                return Err("empty pin tool name".into());
            }
            if !tool.path.starts_with('/') || tool.path.split('/').any(|part| part == "..") {
                return Err(format!("{name}: expected absolute path without '..', got {:?}", tool.path));
            }
        }
        Ok(Self(raw.tools))
    }
}

impl Manifest {
    pub fn into_tools(self) -> BTreeMap<String, Tool> { self.0 }
}
