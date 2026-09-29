//! Read-only process and preservation inventory. Loaded file identity is
//! observed separately from the current binary; no process is stopped and no
//! worktree is declared accepted or disposable by this report.
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

use crate::worker::process;
use serde_json::{Value, json};

fn output(program: &str, args: &[&str]) -> Result<String, String> {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let result = process::run(Path::new(program), &args, b"", Duration::from_secs(10), &[])
        .map_err(|e| e.to_string())?;
    if result.timed_out || result.return_code != 0 {
        return Err(format!(
            "{program} observation unavailable (timeout {}, exit {})",
            result.timed_out, result.return_code
        ));
    }
    String::from_utf8(result.stdout).map_err(|e| e.to_string())
}

pub fn parse_processes(text: &str) -> Vec<Value> {
    text.lines().filter_map(|line| {
        let words: Vec<_> = line.split_whitespace().collect();
        if words.len() < 9 { return None; }
        let pid = words[0].parse::<u32>().ok()?;
        let path = Path::new(words[6]);
        if path.file_name()?.to_str()? != "scalens" || words[7] != "opus" || !["mcp", "job-run"].contains(&words[8]) { return None; }
        Some(json!({"pid":pid,"started_at_local":words[1..6].join(" "),"executable_path":words[6],"kind":words[8],"loaded_identity":"unknown"}))
    }).collect()
}

/// Parse lsof's loaded executable records, ignoring libraries and incomplete
/// records. Device/inode identify loaded bytes even after an atomic rebuild.
pub fn loaded_files(text: &str) -> BTreeMap<u32, (String, u64, u64)> {
    let mut result = BTreeMap::new();
    let (mut pid, mut dev, mut inode) = (None, None, None);
    for line in text.lines() {
        if let Some(value) = line.strip_prefix('p') {
            pid = value.parse::<u32>().ok();
            dev = None;
            inode = None;
        } else if line.starts_with('f') {
            dev = None;
            inode = None;
        } else if let Some(value) = line.strip_prefix('D') {
            dev = u64::from_str_radix(value.trim_start_matches("0x"), 16).ok();
        } else if let Some(value) = line.strip_prefix('i') {
            inode = value.parse::<u64>().ok();
        } else if let Some(value) = line.strip_prefix('n') {
            let value = value.strip_suffix(" (deleted)").unwrap_or(value);
            if Path::new(value).file_name().is_some_and(|v| v == "scalens")
                && let (Some(pid), Some(dev), Some(inode)) = (pid, dev, inode)
            {
                result.insert(pid, (value.to_owned(), dev, inode));
            }
        }
    }
    result
}

pub fn identity(current: Option<(u64, u64)>, loaded: Option<(u64, u64)>) -> &'static str {
    match (current, loaded) {
        (Some(a), Some(b)) if a == b => "matches_current_file",
        (Some(_), Some(_)) => "different_loaded_file",
        _ => "unknown",
    }
}

pub fn report(repository: &Path, state: &Path) -> Value {
    let current = repository.join("apps/session-command-center-preview/target/release/scalens");
    let metadata = fs::metadata(&current).ok().map(|m| (m.dev(), m.ino()));
    let ps = if metadata.is_some() {
        output("/bin/ps", &["-axo", "pid=,lstart=,args="])
    } else {
        Err("release binary absent; runtime process observation unavailable".to_owned())
    };
    let mut processes = ps.as_ref().map(|s| parse_processes(s)).unwrap_or_default();
    processes.retain(|process| process["executable_path"].as_str() == current.to_str());
    let pids = processes
        .iter()
        .filter_map(|p| p["pid"].as_u64())
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let loaded = if pids.is_empty() {
        Ok(String::new())
    } else {
        output(
            "/usr/sbin/lsof",
            &["-a", "-p", &pids, "-d", "txt", "-F", "pDin"],
        )
    };
    let files = loaded.as_ref().map(|s| loaded_files(s)).unwrap_or_default();
    for process in &mut processes {
        let loaded = files.get(&(process["pid"].as_u64().unwrap_or_default() as u32));
        process["loaded_identity"] = json!(identity(metadata, loaded.map(|(_, d, i)| (*d, *i))));
        process["loaded_file"] = loaded
            .map(|(path, dev, inode)| json!({"path":path,"device":dev,"inode":inode}))
            .unwrap_or(Value::Null);
    }
    let git = repository.to_str().map_or_else(
        || Err("non-UTF8 repository path".into()),
        |path| output("git", &["-C", path, "worktree", "list", "--porcelain"]),
    );
    let worktrees = git.as_ref().map(|text| text.split("\n\n").filter(|s| !s.trim().is_empty()).map(|record| {
        let fields: BTreeMap<_,_> = record.lines().map(|line| line.split_once(' ').unwrap_or((line,""))).collect();
        json!({"path":fields.get("worktree"),"head":fields.get("HEAD"),"branch":fields.get("branch"),"locked":fields.contains_key("locked"),"prunable":fields.contains_key("prunable"),"acceptance":"unknown","ownership":"requires_job_and_lease_check"})
    }).collect::<Vec<_>>()).unwrap_or_default();
    let jobs = crate::opus::jobs::open_jobs(state)
        .unwrap_or_else(|e| json!({"status":"unknown","error":e.to_string()}));
    json!({"schema_version":1,"current_binary":{"path":current,"device_inode":metadata},"processes":processes,"process_observation_error":ps.err(),"loaded_file_observation_error":loaded.err(),"open_jobs":jobs,"registered_worktrees":worktrees,"worktree_observation_error":git.err(),"note":"File identity is observed provenance, not a version string or acceptance. Missing observations remain unknown. This inventory never stops processes, reconciles jobs, deletes or prunes worktrees."})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_and_unobservable_processes_remain_distinct() {
        let processes = parse_processes(
            "123 Wed Sep 30 00:26:15 2026 /x/scalens opus mcp\n124 Wed Sep 30 00:26:16 2026 /x/scalens opus job-run --job-id hidden\n125 Wed Sep 30 00:26:17 2026 /x/scalens doctor\n126 Wed Sep 30 00:26:17 2026 /x/not-scalens opus mcp",
        );
        assert_eq!(processes.len(), 2);
        assert_eq!(processes[0]["pid"], 123);
        assert!(processes[1].get("args").is_none());
        let files = loaded_files(
            "p123\nftxt\nD0x10\ni20\nn/x/scalens\nftxt\nD0x10\ni30\nn/usr/lib/dyld\np124\nftxt\nD0x10\ni21\nn/x/scalens (deleted)\np127\nn/x/scalens",
        );
        assert_eq!(files.len(), 2);
        assert_eq!(
            identity(Some((16, 20)), files.get(&123).map(|(_, d, i)| (*d, *i))),
            "matches_current_file"
        );
        assert_eq!(
            identity(Some((16, 20)), files.get(&124).map(|(_, d, i)| (*d, *i))),
            "different_loaded_file"
        );
        assert_eq!(identity(Some((16, 20)), None), "unknown");
        assert_eq!(identity(None, Some((16, 20))), "unknown");
    }
}
