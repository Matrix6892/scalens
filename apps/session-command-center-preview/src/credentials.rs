//! Minimal credential extraction for containment proxies.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::Value;
use thiserror::Error;

use crate::worker::read_file;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct CredentialError(String);

fn error(message: impl Into<String>) -> CredentialError {
    CredentialError(message.into())
}

pub fn opencode_provider_key(provider: &str, auth_file: &Path) -> Result<String, CredentialError> {
    if !matches!(provider, "openrouter" | "opencode-go") {
        return Err(error("provider is not allowlisted"));
    }
    let metadata =
        fs::symlink_metadata(auth_file).map_err(|_| error("auth file is unavailable"))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(error("auth file must be a regular non-symlink file"));
    }
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(error("auth file must not be group/world accessible"));
    }
    if metadata.len() == 0 || metadata.len() > 1_000_000 {
        return Err(error("auth file size is invalid"));
    }
    let bytes = read_file(auth_file, 1_000_000, "auth file").map_err(error)?;
    let document: Value =
        serde_json::from_slice(&bytes).map_err(|_| error("auth file is not valid JSON"))?;
    let root = document
        .as_object()
        .ok_or_else(|| error("auth file root must be an object"))?;
    let entry = root
        .get(provider)
        .and_then(Value::as_object)
        .ok_or_else(|| error("provider credential is missing"))?;
    if entry.keys().map(String::as_str).collect::<BTreeSet<_>>()
        != ["key", "type"].into_iter().collect()
    {
        return Err(error("provider credential shape is unsupported"));
    }
    if entry["type"] != "api" {
        return Err(error("provider API credential is unusable"));
    }
    let key = entry["key"]
        .as_str()
        .filter(|key| key.len() >= 16 && !key.chars().any(char::is_whitespace))
        .ok_or_else(|| error("provider API credential is unusable"))?;
    Ok(key.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn provider_and_file_shape_fail_closed() {
        let mut file = NamedTempFile::new().unwrap();
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))
            .unwrap();
        write!(
            file,
            "{}",
            serde_json::json!({"openrouter": {"type": "api", "key": "1234567890abcdef"}})
        )
        .unwrap();
        assert_eq!(
            opencode_provider_key("openrouter", file.path()).unwrap(),
            "1234567890abcdef"
        );
        assert!(opencode_provider_key("unknown", file.path()).is_err());
    }
}
