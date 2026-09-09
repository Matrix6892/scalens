//! Query-time, bounded inspection of raw provider history. Nothing is persisted
//! or promoted to reviewed project memory by this reader.
use std::fs::File;
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;

pub(crate) const FILE_LIMIT: usize = 8 * 1024 * 1024;
pub(crate) const SEARCH_LIMIT: usize = 64 * 1024 * 1024;

pub(crate) struct HistoryScan {
    pub matched: bool,
    pub bytes: usize,
    pub truncated: bool,
}

pub(crate) fn search(
    path: &Path,
    provider: &str,
    query: &str,
    limit: usize,
) -> Result<HistoryScan> {
    let file = File::open(path).context("open provider history")?;
    let reader: Box<dyn Read> = match provider {
        "codex" => Box::new(file),
        "deepseek-harness" => Box::new(zstd::stream::read::Decoder::new(file)?),
        _ => {
            return Ok(HistoryScan {
                matched: false,
                bytes: 0,
                truncated: false,
            });
        }
    };
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    let truncated = bytes.len() > limit;
    bytes.truncate(limit);
    let query = query.trim().to_lowercase();
    let matched = bytes
        .split(|byte| *byte == b'\n')
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .any(|value| {
            let mut texts = Vec::new();
            match (provider, value.get("type").and_then(Value::as_str)) {
                ("codex", Some("event_msg"))
                    if matches!(
                        value.pointer("/payload/type").and_then(Value::as_str),
                        Some("user_message" | "agent_message")
                    ) =>
                {
                    if let Some(text) = value.pointer("/payload/message").and_then(Value::as_str) {
                        texts.push(text);
                    }
                }
                ("codex", Some("response_item"))
                    if value.pointer("/payload/type").and_then(Value::as_str)
                        == Some("agent_message") =>
                {
                    collect_text(&value["payload"]["content"], &mut texts);
                }
                ("codex", Some("response_item"))
                    if value.pointer("/payload/type").and_then(Value::as_str)
                        == Some("message")
                        && matches!(
                            value.pointer("/payload/role").and_then(Value::as_str),
                            Some("user" | "assistant")
                        ) =>
                {
                    collect_text(&value["payload"]["content"], &mut texts);
                }
                ("deepseek-harness", Some("user/message" | "assistant/message")) => {
                    collect_text(&value["data"]["content"], &mut texts);
                    collect_text(&value["data"]["message"]["content"], &mut texts);
                    collect_text(&value["data"]["message"], &mut texts);
                }
                _ => {}
            }
            texts.join(" ").to_lowercase().contains(&query)
        });
    Ok(HistoryScan {
        matched,
        bytes: bytes.len(),
        truncated,
    })
}

fn collect_text<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    if let Some(text) = value.as_str() {
        out.push(text);
    }
    if let Some(items) = value.as_array() {
        for item in items {
            if matches!(
                item.get("type").and_then(Value::as_str),
                Some("text" | "input_text" | "output_text")
            ) && let Some(text) = item.get("text").and_then(Value::as_str)
            {
                out.push(text);
            }
        }
    }
}
