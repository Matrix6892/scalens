use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use thiserror::Error;

const MAX_OUTPUT: usize = 64 * 1024 * 1024;
const IO_CHUNK: usize = 64 * 1024;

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
    let started = Instant::now();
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
    let result = exchange(&mut child, input, started, timeout);
    if let Err(error) = result {
        // A broken pipe, read error or oversized output must not leave a CLI
        // running after its caller has received an error.
        stop_and_reap(&mut child).map_err(|cleanup| {
            ProcessError(format!("{error}; process cleanup failed: {cleanup}"))
        })?;
        return Err(error);
    }
    result
}

fn exchange(
    child: &mut Child,
    mut input: &[u8],
    started: Instant,
    timeout: Duration,
) -> Result<ProcessOutput, ProcessError> {
    let mut stdin = child.stdin.take();
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    for fd in [
        stdin.as_ref().map(AsRawFd::as_raw_fd),
        stdout.as_ref().map(AsRawFd::as_raw_fd),
        stderr.as_ref().map(AsRawFd::as_raw_fd),
    ]
    .into_iter()
    .flatten()
    {
        // These descriptors are owned by this invocation. Nonblocking I/O is
        // necessary even after poll: a ready pipe need not fit an entire Brief.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags == -1 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } == -1
        {
            return Err(ProcessError(format!(
                "cannot configure process pipe: {}",
                io::Error::last_os_error()
            )));
        }
    }
    let mut stdout_bytes = Vec::new();
    let mut stderr_bytes = Vec::new();
    let mut status = None;
    loop {
        if started.elapsed() >= timeout {
            let status = stop_and_reap(child)?;
            return Ok(ProcessOutput {
                stdout: stdout_bytes,
                stderr: stderr_bytes,
                return_code: status.code().unwrap_or(-1),
                timed_out: true,
            });
        }
        if status.is_none() {
            status = child
                .try_wait()
                .map_err(|cause| ProcessError(format!("cannot wait for process: {cause}")))?;
        }
        if stdin.is_none()
            && stdout.is_none()
            && stderr.is_none()
            && let Some(status) = status
        {
            return Ok(ProcessOutput {
                stdout: stdout_bytes,
                stderr: stderr_bytes,
                return_code: status.code().unwrap_or(-1),
                timed_out: false,
            });
        }
        let mut pipes = [
            poll_descriptor(stdin.as_ref(), libc::POLLOUT),
            poll_descriptor(stdout.as_ref(), libc::POLLIN),
            poll_descriptor(stderr.as_ref(), libc::POLLIN),
        ];
        // Poll in short slices so child exit is observed even after all pipes
        // close. Recompute the same deadline on EINTR; never restart its budget.
        let remaining = timeout.saturating_sub(started.elapsed());
        let poll_ms = remaining.as_millis().clamp(1, 10) as i32;
        let ready = unsafe { libc::poll(pipes.as_mut_ptr(), pipes.len() as libc::nfds_t, poll_ms) };
        if ready == -1 {
            let cause = io::Error::last_os_error();
            if cause.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(ProcessError(format!("cannot poll process pipes: {cause}")));
        }
        if started.elapsed() >= timeout {
            continue;
        }
        // At most one bounded operation per stream per turn. A producer which
        // never stops writing cannot starve stderr, stdin or the deadline.
        read_ready(&mut stdout, &mut stdout_bytes)?;
        read_ready(&mut stderr, &mut stderr_bytes)?;
        if let Some(writer) = stdin.as_mut() {
            match writer.write(&input[..input.len().min(IO_CHUNK)]) {
                Ok(0) => {
                    return Err(ProcessError(
                        "cannot write process input: write zero".into(),
                    ));
                }
                Ok(count) => {
                    input = &input[count..];
                    if input.is_empty() {
                        stdin = None;
                    }
                }
                Err(cause)
                    if matches!(
                        cause.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) => {}
                Err(cause) => {
                    return Err(ProcessError(format!("cannot write process input: {cause}")));
                }
            }
        }
    }
}

fn poll_descriptor(stream: Option<&impl AsRawFd>, events: libc::c_short) -> libc::pollfd {
    libc::pollfd {
        fd: stream.map_or(-1, AsRawFd::as_raw_fd),
        events,
        revents: 0,
    }
}

fn read_ready(reader: &mut Option<impl Read>, bytes: &mut Vec<u8>) -> Result<(), ProcessError> {
    let Some(stream) = reader.as_mut() else {
        return Ok(());
    };
    let mut buffer = [0_u8; IO_CHUNK];
    match stream.read(&mut buffer) {
        Ok(0) => *reader = None,
        Ok(count) => {
            if bytes.len().saturating_add(count) > MAX_OUTPUT {
                return Err(ProcessError("process output exceeded 64 MiB".into()));
            }
            bytes.extend_from_slice(&buffer[..count]);
        }
        Err(cause)
            if matches!(
                cause.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
            ) => {}
        Err(cause) => return Err(ProcessError(format!("cannot read process output: {cause}"))),
    }
    Ok(())
}

fn stop_and_reap(child: &mut Child) -> Result<ExitStatus, ProcessError> {
    let pid = i32::try_from(child.id())
        .ok()
        .filter(|pid| *pid > 0)
        .ok_or_else(|| ProcessError("child process id is invalid".into()))?;
    // The fresh process group also covers descendants retaining a pipe after
    // the direct child has exited. No blocking reader threads survive cleanup.
    if unsafe { libc::kill(-pid, libc::SIGKILL) } != 0 {
        child.kill().map_err(|cause| {
            ProcessError(format!("cannot stop process group or child: {cause}"))
        })?;
    }
    child
        .wait()
        .map_err(|cause| ProcessError(format!("cannot reap stopped process: {cause}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::Instant;

    fn shell(script: &str, input: &[u8], timeout: Duration) -> Result<ProcessOutput, ProcessError> {
        run(
            Path::new("/bin/sh"),
            &["-c".into(), script.into()],
            input,
            timeout,
            &[],
        )
    }

    #[test]
    fn deadline_includes_stdin_backpressure() {
        let started = Instant::now();
        let result = shell(
            "sleep 2; cat >/dev/null",
            &vec![b'x'; 4 * 1024 * 1024],
            Duration::from_millis(100),
        )
        .unwrap();
        assert!(result.timed_out, "{result:?}");
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn deadline_includes_descendant_held_output_pipes() {
        let started = Instant::now();
        let result = shell(
            "sleep 2 & printf parent-done",
            b"",
            Duration::from_millis(100),
        )
        .unwrap();
        assert!(result.timed_out, "{result:?}");
        assert_eq!(result.stdout, b"parent-done");
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn excessive_output_stops_process_without_waiting_for_its_exit() {
        let started = Instant::now();
        let result = shell(
            "dd if=/dev/zero bs=1048576 count=65 2>/dev/null; sleep 2",
            b"",
            Duration::from_secs(5),
        );
        assert!(result.unwrap_err().to_string().contains("exceeded 64 MiB"));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn output_before_input_does_not_deadlock_and_preserves_large_streams() {
        let input = vec![b'x'; 4 * 1024 * 1024];
        let result = shell(
            "dd if=/dev/zero bs=1048576 count=1 2>/dev/null; \
             (dd if=/dev/zero bs=1048576 count=1 2>/dev/null) >&2; cat; exit 7",
            &input,
            Duration::from_secs(5),
        )
        .unwrap();
        assert!(!result.timed_out);
        assert_eq!(result.return_code, 7);
        assert_eq!(result.stdout.len(), 5 * 1024 * 1024);
        assert!(result.stdout[..1024 * 1024].iter().all(|byte| *byte == 0));
        assert_eq!(result.stdout[1024 * 1024..], input);
        assert_eq!(result.stderr, vec![0; 1024 * 1024]);
    }

    #[test]
    fn continuous_output_does_not_starve_other_streams_or_deadline() {
        let started = Instant::now();
        let result = shell(
            "printf warning >&2; while :; do printf still-running; done",
            b"",
            Duration::from_millis(100),
        )
        .unwrap();
        assert!(result.timed_out);
        assert_eq!(result.return_code, -1);
        assert!(!result.stdout.is_empty());
        assert_eq!(result.stderr, b"warning");
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn timeout_kills_descendants_even_after_the_direct_child_exits() {
        let temp = tempfile::tempdir().unwrap();
        let marker = temp.path().join("descendant-survived");
        let result = run(
            Path::new("/bin/sh"),
            &[
                "-c".into(),
                "(sleep 0.4; printf leaked > \"$1\") & printf parent-done".into(),
                "--".into(),
                marker.as_os_str().into(),
            ],
            b"",
            Duration::from_millis(100),
            &[],
        )
        .unwrap();
        assert!(result.timed_out);
        assert_eq!(result.stdout, b"parent-done");
        std::thread::sleep(Duration::from_millis(500));
        assert!(!marker.exists(), "descendant survived timeout cleanup");
    }

    #[test]
    fn input_error_kills_and_reaps_the_direct_child() {
        let temp = tempfile::tempdir().unwrap();
        let pid_path = temp.path().join("pid");
        let started = Instant::now();
        let result = run(
            Path::new("/bin/sh"),
            &[
                "-c".into(),
                "printf '%s' $$ > \"$1\"; exec 0<&-; sleep 2".into(),
                "--".into(),
                pid_path.as_os_str().into(),
            ],
            &vec![b'x'; 4 * 1024 * 1024],
            Duration::from_secs(5),
            &[],
        );
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("cannot write process input")
        );
        assert!(started.elapsed() < Duration::from_secs(1));
        let pid: i32 = std::fs::read_to_string(pid_path).unwrap().parse().unwrap();
        assert_eq!(
            unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) },
            -1
        );
        assert_eq!(
            io::Error::last_os_error().raw_os_error(),
            Some(libc::ECHILD)
        );
        assert_eq!(unsafe { libc::kill(pid, 0) }, -1, "child is still alive");
    }

    #[test]
    fn zero_timeout_is_classified_as_timeout() {
        let started = Instant::now();
        let result = shell("sleep 2", b"", Duration::ZERO).unwrap();
        assert!(result.timed_out);
        assert_eq!(result.return_code, -1);
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
