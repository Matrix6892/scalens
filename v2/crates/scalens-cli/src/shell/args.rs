use super::Result;
use std::collections::BTreeMap;

pub struct Args {
    options: BTreeMap<String, String>,
    pub files: Vec<String>,
}

impl Args {
    pub fn parse(
        mut tokens: impl Iterator<Item = String>,
        schema: &str,
        files: bool,
    ) -> Result<Self> {
        let mut parsed = Self {
            options: BTreeMap::new(),
            files: Vec::new(),
        };
        while let Some(token) = tokens.next() {
            if let Some(key) = token.strip_prefix("--") {
                let value = if key == "json"
                    || schema
                        .split_whitespace()
                        .any(|s| s.strip_prefix('!') == Some(key))
                {
                    String::new()
                } else if schema.split_whitespace().any(|s| s == key) {
                    tokens
                        .next()
                        .filter(|v| !v.starts_with("--"))
                        .ok_or_else(|| format!("missing value for {token}"))?
                } else {
                    return Err(format!("unknown option {token}").into());
                };
                if parsed.options.insert(key.into(), value).is_some() {
                    return Err(format!("duplicate {token}").into());
                }
            } else if files {
                parsed.files.push(token);
            } else {
                return Err(format!("unexpected argument {token}").into());
            }
        }
        Ok(parsed)
    }
    pub fn opt(&self, key: &str) -> Option<&str> {
        self.options.get(key).map(String::as_str)
    }
    pub fn has(&self, key: &str) -> bool {
        self.options.contains_key(key)
    }
    pub fn get(&self, key: &str) -> Result<&str> {
        self.opt(key)
            .ok_or_else(|| format!("required --{key}").into())
    }
}
