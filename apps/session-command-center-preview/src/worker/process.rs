use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use thiserror::Error;
use wait_timeout::ChildExt;

const MAX_OUTPUT: usize = 64 * 1024 * 1024;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct ProcessError(String);

#[derive(Debug)]
pub struct ProcessOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub return_code: i32,
    pub timed_out: bool,
}

pub fn run(
    program: &std::path::Path,
    args: &[OsString],
    input: &[u8],
    timeout: Duration,
    remove_environment: &[&str],
) -> Result<ProcessOutput, ProcessError> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(if input.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    for name in remove_environment {
        command.env_remove(name);
    }
    let mut child = command
        .spawn()
        .map_err(|cause| ProcessError(format!("cannot launch {}: {cause}", program.display())))?;
    if !input.is_empty() {
        child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(input)
            .map_err(|cause| ProcessError(format!("cannot write process input: {cause}")))?;
    }
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ProcessError("process stdout is unavailable".into()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| ProcessError("process stderr is unavailable".into()))?;
    let stdout_reader = thread::spawn(move || read_bounded(stdout));
    let stderr_reader = thread::spawn(move || read_bounded(stderr));
    let status = child
        .wait_timeout(timeout)
        .map_err(|cause| ProcessError(format!("cannot wait for process: {cause}")))?;
    let timed_out = status.is_none();
    let status = if let Some(status) = status {
        status
    } else {
        let pid = i32::try_from(child.id())
            .map_err(|_| ProcessError("child process id does not fit i32".into()))?;
        if pid <= 0 {
            return Err(ProcessError("child process id is invalid".into()));
        }
        // The child starts a fresh process group, so this also stops any CLI
        // descendants without touching unrelated processes.
        let group_kill = unsafe { libc::kill(-pid, libc::SIGKILL) };
        if group_kill != 0 {
            child.kill().map_err(|cause| {
                ProcessError(format!(
                    "cannot stop timed-out process group or child: {cause}"
                ))
            })?;
        }
        child
            .wait()
            .map_err(|cause| ProcessError(format!("cannot reap timed-out process: {cause}")))?
    };
    let stdout = stdout_reader
        .join()
        .map_err(|_| ProcessError("stdout reader panicked".into()))??;
    let stderr = stderr_reader
        .join()
        .map_err(|_| ProcessError("stderr reader panicked".into()))??;
    Ok(ProcessOutput {
        stdout,
        stderr,
        return_code: status.code().unwrap_or(-1),
        timed_out,
    })
}

fn read_bounded(mut reader: impl Read) -> Result<Vec<u8>, ProcessError> {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|cause| ProcessError(format!("cannot read process output: {cause}")))?;
        if count == 0 {
            return Ok(bytes);
        }
        if bytes.len().saturating_add(count) > MAX_OUTPUT {
            return Err(ProcessError("process output exceeded 64 MiB".into()));
        }
        bytes.extend_from_slice(&buffer[..count]);
    }
}
