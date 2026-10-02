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
        let mut rest = line.trim_start();
        let mut header = Vec::with_capacity(6);
        for _ in 0..6 {
            let (word, remaining) = rest.split_once(char::is_whitespace)?;
            header.push(word);
            rest = remaining.trim_start();
        }
        let pid = header[0].parse::<u32>().ok()?;
        // ps does not quote argv. Keep spaces in the launch pathname, and
        // discard the arguments after the two bridge command words.
        let (path, kind) = rest.match_indices(" opus ").find_map(|(at, _)| {
            let path = &rest[..at];
            let kind = rest[at + " opus ".len()..].split_whitespace().next()?;
            (Path::new(path).file_name().is_some_and(|v| v == "scalens")
                && ["mcp", "job-run"].contains(&kind)).then_some((path, kind))
        })?;
        Some(json!({"pid":pid,"started_at_local":header[1..].join(" "),"executable_path":path,"kind":kind,"loaded_identity":"unknown"}))
    }).collect()
}

#[derive(Debug)]
pub struct LoadedFile {
    pub path: String,
    pub device: Option<u64>,
    pub inode: Option<u64>,
}

impl LoadedFile {
    fn identity(&self) -> Option<(u64, u64)> {
        self.device.zip(self.inode)
    }
}

/// Keep an observed executable pathname even if its device/inode is unknown.
/// Libraries do not establish bridge ownership or replace its executable.
pub fn loaded_files(text: &str) -> BTreeMap<u32, LoadedFile> {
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
                && let Some(pid) = pid
            {
                result.insert(
                    pid,
                    LoadedFile {
                        path: value.to_owned(),
                        device: dev,
                        inode,
                    },
                );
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

fn process_inventory(
    current: &Path,
    metadata: Option<(u64, u64)>,
    processes: Vec<Value>,
    files: &BTreeMap<u32, LoadedFile>,
) -> Vec<Value> {
    processes
        .into_iter()
        .filter_map(|mut process| {
            let loaded = files.get(&(process["pid"].as_u64()? as u32));
            // A known foreign executable wins over a launch alias that now points
            // here. Without loaded provenance, only our explicit launch path is
            // attributable; a basename or PATH entry alone proves nothing.
            let ours = loaded.map_or_else(
                || process["executable_path"].as_str() == current.to_str(),
                |file| Path::new(&file.path) == current,
            );
            if !ours {
                return None;
            }
            process["loaded_identity"] =
                json!(identity(metadata, loaded.and_then(LoadedFile::identity)));
            let loaded_file = loaded
                .map(|file| {
                    // Publish the observed executable path, never inferred argv text.
                    process["executable_path"] = json!(file.path);
                    json!({"path":file.path,"device":file.device,"inode":file.inode})
                })
                .unwrap_or(Value::Null);
            process["loaded_file"] = loaded_file;
            Some(process)
        })
        .collect()
}

pub fn report(repository: &Path, state: &Path) -> Value {
    // Resolve the directory rather than the release file: a live process can
    // outlast that file, and symlinked repository roots share its pathname.
    let root = repository
        .canonicalize()
        .unwrap_or_else(|_| repository.to_path_buf());
    let current = root.join("apps/session-command-center-preview/target/release/scalens");
    let metadata = fs::metadata(&current).ok().map(|m| (m.dev(), m.ino()));
    let ps = output("/bin/ps", &["-axo", "pid=,lstart=,args="]);
    let processes = ps.as_ref().map(|s| parse_processes(s)).unwrap_or_default();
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
    let processes = process_inventory(&current, metadata, processes, &files);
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
        assert_eq!(files.len(), 3);
        assert_eq!(
            identity(
                Some((16, 20)),
                files.get(&123).and_then(LoadedFile::identity)
            ),
            "matches_current_file"
        );
        assert_eq!(
            identity(
                Some((16, 20)),
                files.get(&124).and_then(LoadedFile::identity)
            ),
            "different_loaded_file"
        );
        assert_eq!(identity(Some((16, 20)), None), "unknown");
        assert_eq!(identity(None, Some((16, 20))), "unknown");
        assert_eq!(files[&127].path, "/x/scalens");
        assert_eq!(files[&127].identity(), None);
    }

    #[test]
    fn launch_paths_keep_spaces_without_publishing_arguments() {
        let processes = parse_processes(
            "  123   Wed Sep 30 00:26:15 2026 /repo with spaces/scalens opus job-run --job-id private-argument\n124 Wed Sep 30 00:26:15 2026 scalens opus mcp\n125 Wed Sep 30 00:26:15 2026 /x/not-scalens opus mcp\n126 Wed Sep 30 00:26:15 2026 /x/scalens opus mcp-other",
        );
        assert_eq!(processes.len(), 2);
        assert_eq!(processes[0]["executable_path"], "/repo with spaces/scalens");
        assert_eq!(processes[0]["kind"], "job-run");
        assert_eq!(processes[1]["executable_path"], "scalens");
        assert!(
            !serde_json::to_string(&processes)
                .unwrap()
                .contains("private-argument")
        );
    }

    #[test]
    fn loaded_paths_scope_aliases_and_exclude_foreign_checkouts() {
        let current = Path::new("/repo with spaces/target/release/scalens");
        let processes = parse_processes(
            "1 Wed Sep 30 00:26:15 2026 /repo with spaces/target/release/scalens opus mcp --private secret\n2 Wed Sep 30 00:26:15 2026 /usr/local/bin/scalens opus mcp\n3 Wed Sep 30 00:26:15 2026 scalens opus job-run --job-id secret\n4 Wed Sep 30 00:26:15 2026 /repo with spaces/target/release/scalens opus mcp\n5 Wed Sep 30 00:26:15 2026 /other/target/release/scalens opus mcp\n6 Wed Sep 30 00:26:15 2026 /repo with spaces/target/release/scalens opus mcp\n7 Wed Sep 30 00:26:15 2026 /usr/local/bin/scalens opus mcp\n8 Wed Sep 30 00:26:15 2026 scalens opus mcp",
        );
        let files = loaded_files(
            "p1\nftxt\nD0x10\ni19\nn/repo with spaces/target/release/scalens (deleted)\np2\nftxt\nD0x10\ni20\nn/repo with spaces/target/release/scalens\np3\nftxt\nD0x10\nn/repo with spaces/target/release/scalens\np4\nftxt\nn/other/target/release/scalens\np5\nftxt\nD0x10\ni20\nn/other/target/release/scalens",
        );
        let inventory = process_inventory(current, Some((16, 20)), processes.clone(), &files);
        assert_eq!(
            inventory
                .iter()
                .map(|p| p["pid"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            [1, 2, 3, 6]
        );
        assert_eq!(inventory[0]["loaded_identity"], "different_loaded_file");
        assert_eq!(inventory[1]["loaded_identity"], "matches_current_file");
        assert_eq!(inventory[2]["loaded_identity"], "unknown");
        assert_eq!(
            inventory[2]["loaded_file"]["path"],
            current.to_str().unwrap()
        );
        assert_eq!(inventory[2]["loaded_file"]["inode"], Value::Null);
        assert_eq!(inventory[3]["loaded_identity"], "unknown");
        assert_eq!(inventory[3]["loaded_file"], Value::Null);
        assert!(
            !serde_json::to_string(&inventory)
                .unwrap()
                .contains("secret")
        );

        // No current release metadata is needed to inventory surviving bridge
        // processes; comparison remains unknown rather than losing their paths.
        let missing_release = process_inventory(current, None, processes, &files);
        assert_eq!(missing_release.len(), 4);
        assert!(
            missing_release
                .iter()
                .all(|p| p["loaded_identity"] == "unknown")
        );
    }
}
