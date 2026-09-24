//! Bounded local process execution for the Claude bridge and controller probes.
//!
//! Input is a command, its environment, a timeout, and a combined output byte limit.
//! Callers may also supply stdin, a stdout line callback, and retained capture.
//! A run returns retained stdout, stderr, exit status, and its first failure;
//! retained output survives that failure. The owned process group is killed
//! on timeout or output overflow. Pipes drain for at most `PIPE_DRAIN_GRACE`;
//! readers stop within `READER_POLL_MILLISECONDS` after the run ends.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use super::error::BridgeError;
use super::evidence::{self, Capture, ProcessObservation};

#[derive(Debug)]
pub(crate) struct ProcessResult {
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    pub(crate) exit_code: Option<i32>,
}

/// One finished process run: the output it retained, and the first failure
/// observed while it ran. The output survives the failure.
pub(crate) struct ProcessRun {
    pub(crate) result: ProcessResult,
    pub(crate) failure: Option<BridgeError>,
}

impl ProcessRun {
    pub(super) fn into_result(self) -> Result<ProcessResult, BridgeError> {
        match self.failure {
            Some(error) => Err(error),
            None => Ok(self.result),
        }
    }
}

pub(super) type StdoutCallback = Box<dyn FnMut(&str) -> Result<(), BridgeError> + Send>;

/// How long the controller still waits for its pipe readers once the owned
/// process group was killed, and for a killed process to be reaped. A chosen,
/// revisable bound, not a product guarantee: a descendant that left the group
/// can hold a pipe open indefinitely, and the controller must not wait for it.
const PIPE_DRAIN_GRACE: Duration = Duration::from_secs(2);

/// Bytes read from a pipe at a time. Each retained task chunk is synced before
/// it is parsed, so a larger read means fewer syncs for the same output.
const PIPE_READ_BYTES: usize = 64 * 1024;

/// How long a reader waits for its pipe before it re-checks whether its run
/// ended. It bounds how long a reader outlives the controller, so a descendant
/// that left the process group cannot leak a blocked thread into the
/// long-lived server.
const READER_POLL_MILLISECONDS: libc::c_int = 50;

/// What the pipe readers of one process share with its controller.
struct Shared {
    output_count: AtomicUsize,
    output_limit: usize,
    truncated: AtomicBool,
    failures: Mutex<Failures>,
    capture: Option<Arc<Capture>>,
    stdout: Mutex<Vec<u8>>,
    stderr: Mutex<Vec<u8>>,
    /// Set once this run is over: no reader may hold a pipe or this state after
    /// the controller stopped waiting for it.
    stop: AtomicBool,
}

/// The first failure observed is the one the caller receives. A later one,
/// such as a timeout reached while the first was being terminated, is kept as
/// a secondary fact and never replaces it.
#[derive(Default)]
struct Failures {
    first: Option<BridgeError>,
    secondary: Vec<String>,
}

impl Shared {
    fn fail(&self, error: BridgeError) {
        let mut failures = evidence::locked(&self.failures);
        if failures.first.is_none() {
            failures.first = Some(error);
        } else {
            failures
                .secondary
                .push(format!("{}: {}", error.code, error.message));
        }
    }

    fn first_failure_code(&self) -> Option<String> {
        evidence::locked(&self.failures)
            .first
            .as_ref()
            .map(|error| error.code.clone())
    }

    /// Reserve retention for a chunk of `size` bytes: all of it, or the prefix
    /// that reaches the combined limit. The reservation precedes any write, so
    /// both streams together never retain more than the limit.
    fn reserve(&self, size: usize) -> usize {
        let mut allowed = 0;
        let _ = self
            .output_count
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |used| {
                allowed = size.min(self.output_limit.saturating_sub(used));
                Some(used + allowed)
            });
        allowed
    }

    /// Retain one chunk: durably in the task capture first, then in memory.
    fn retain(&self, is_stdout: bool, chunk: &[u8]) -> Result<(), BridgeError> {
        if chunk.is_empty() {
            return Ok(());
        }
        if let Some(capture) = &self.capture {
            capture.persist(is_stdout, chunk)?;
        }
        evidence::locked(if is_stdout {
            &self.stdout
        } else {
            &self.stderr
        })
        .extend_from_slice(chunk);
        Ok(())
    }
}

fn timeout_error(timeout: Duration) -> BridgeError {
    BridgeError::new(
        "claude_timeout",
        format!(
            "Claude Code did not finish within {} seconds.",
            timeout.as_secs()
        ),
        "Retry with a narrower task or a larger timeout. Keep the same session_id for a revision.",
    )
}

/// Wait for `fd` to become readable, in short steps, so a reader also notices
/// that its run is over.
///
/// `false` means the controller stopped waiting for this reader, which must
/// then return without touching the pipe again. Waiting in steps is what keeps
/// a reader from blocking in `read` on a pipe that an escaped descendant still
/// holds open: only the owning thread ever closes its own pipe.
fn wait_for_pipe(fd: RawFd, shared: &Shared) -> bool {
    loop {
        if shared.stop.load(Ordering::SeqCst) {
            return false;
        }
        let mut watched = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // One initialized descriptor this reader owns for the whole call.
        let ready = unsafe { libc::poll(&mut watched, 1, READER_POLL_MILLISECONDS) };
        // Readable, hung up or errored: the read reports it at once. Only a
        // plain timeout goes back to the stop check above.
        if ready > 0 {
            return true;
        }
        if ready < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return true;
        }
    }
}

/// Read one pipe to its end, retaining each chunk before its lines are parsed.
///
/// Lines are cut from bytes and decoded whole, so a character split across two
/// writes reaches the parser exactly as one write would deliver it. The reader
/// returns when the pipe ends, when it observes a failure, or when its run was
/// stopped, and never later than one wait step after that.
fn read_pipe<R: Read + AsRawFd>(
    mut pipe: R,
    is_stdout: bool,
    shared: &Shared,
    mut callback: Option<StdoutCallback>,
) {
    let mut buffer = vec![0_u8; PIPE_READ_BYTES];
    let mut pending = Vec::new();
    loop {
        if !wait_for_pipe(pipe.as_raw_fd(), shared) {
            // The controller already recorded this stream as incomplete, and
            // everything read so far is durable. Nothing is parsed after the
            // run ended, and the pipe is dropped here with this thread.
            return;
        }
        let size = match pipe.read(&mut buffer) {
            Ok(0) => break,
            Ok(size) => size,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => {
                shared.fail(BridgeError::internal(format!(
                    "Claude Code output pipe failed: {error}"
                )));
                return;
            }
        };
        let retained = &buffer[..shared.reserve(size)];
        if let Err(error) = shared.retain(is_stdout, retained) {
            shared.fail(error);
            return;
        }
        if retained.len() < size {
            // The prefix that reached the bound is retained. The rest of this
            // chunk and anything after it is neither kept nor counted.
            shared.truncated.store(true, Ordering::SeqCst);
            shared.fail(BridgeError::new(
                "claude_output_too_large",
                "Claude Code exceeded the bridge's 32 MB output limit.",
                "Request a smaller deliverable or split the delegation into focused parts.",
            ));
            return;
        }
        if is_stdout {
            pending.extend_from_slice(retained);
            while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = pending.drain(..=end).collect();
                if let Err(error) = parse_line(&mut callback, &line) {
                    shared.fail(error);
                    return;
                }
            }
        }
    }
    if let Err(error) = parse_line(&mut callback, &pending) {
        shared.fail(error);
    }
}

fn parse_line(callback: &mut Option<StdoutCallback>, bytes: &[u8]) -> Result<(), BridgeError> {
    let text = String::from_utf8_lossy(bytes);
    let line = text.trim();
    match callback.as_mut() {
        Some(callback) if !line.is_empty() => callback(line),
        _ => Ok(()),
    }
}

/// Start the reader of one pipe. It is detached on purpose: the controller
/// waits for `finished` within a bound instead of joining a reader. The reader
/// itself ends shortly after that bound, so neither the thread, the pipe nor
/// the shared state of the run outlives it.
fn spawn_reader<R: Read + AsRawFd + Send + 'static>(
    pipe: Option<R>,
    is_stdout: bool,
    shared: &Arc<Shared>,
    callback: Option<StdoutCallback>,
    finished: &mpsc::Sender<()>,
) {
    let Some(pipe) = pipe else {
        shared.fail(BridgeError::internal(
            "Claude Code output pipe was unavailable.",
        ));
        let _ = finished.send(());
        return;
    };
    let shared = Arc::clone(shared);
    let finished = finished.clone();
    thread::spawn(move || {
        // The callback is dropped with the reader, before `finished` is sent.
        read_pipe(pipe, is_stdout, &shared, callback);
        let _ = finished.send(());
    });
}

fn kill_child(child: &mut Child) {
    // The process group is owned by this invocation, including tool children.
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    let _ = child.kill();
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_process(
    executable: &Path,
    args: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
    stdin: Option<&str>,
    environment: &BTreeMap<String, String>,
    callback: Option<StdoutCallback>,
    output_limit: usize,
) -> Result<ProcessResult, BridgeError> {
    run_process_with_limit(
        executable,
        args,
        cwd,
        timeout,
        stdin,
        environment,
        callback,
        output_limit,
        None,
    )
    .into_result()
}

/// Reap a process the controller killed, within the same bound as the drain.
fn reap(child: &mut Child) -> Option<ExitStatus> {
    let deadline = Instant::now() + PIPE_DRAIN_GRACE;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
            _ => return None,
        }
    }
}

/// One bounded controller command with its own combined output limit, such as
/// a readiness probe. It kills the whole process group on timeout or overflow.
/// The timeout and overflow codes are this runner's, `claude_timeout` and
/// `claude_output_too_large`; a caller maps them to its own refusal.
pub(crate) fn run_bounded_process(
    executable: &Path,
    args: &[String],
    cwd: &Path,
    timeout: Duration,
    environment: &BTreeMap<String, String>,
    output_limit: usize,
) -> Result<ProcessResult, BridgeError> {
    run_bounded_process_retaining(executable, args, cwd, timeout, environment, output_limit)
        .into_result()
}

/// [`run_bounded_process`] that keeps the output retained until the first
/// failure beside that failure, for a caller that reports a timed-out or
/// overflowing command instead of refusing on it.
pub(crate) fn run_bounded_process_retaining(
    executable: &Path,
    args: &[String],
    cwd: &Path,
    timeout: Duration,
    environment: &BTreeMap<String, String>,
    output_limit: usize,
) -> ProcessRun {
    run_process_with_limit(
        executable,
        args,
        Some(cwd),
        timeout,
        None,
        environment,
        None,
        output_limit,
        None,
    )
}

/// Run one process within a combined output bound and a time bound.
///
/// The first failure observed is the one returned: a stream-guard refusal from
/// `callback`, a pipe error, the output bound, the time bound or a stuck drain.
/// A later failure never replaces it, and the output retained until then stays
/// in the returned run. With `capture`, every retained chunk is durable in the
/// task's raw files before its lines are parsed, and the process observation
/// is recorded there. The owned process group is killed once and reaped, and
/// no wait on the child or its pipes is unbounded.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_process_with_limit(
    executable: &Path,
    args: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
    stdin: Option<&str>,
    environment: &BTreeMap<String, String>,
    callback: Option<StdoutCallback>,
    output_limit: usize,
    capture: Option<Arc<Capture>>,
) -> ProcessRun {
    let started = Instant::now();
    let mut command = Command::new(executable);
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    command.env_clear().envs(environment);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            // Observed: no process exists. This differs from an unknown launch.
            if let Some(capture) = &capture {
                capture.observe(ProcessObservation {
                    launch: "launch_failed",
                    ..Default::default()
                });
            }
            return ProcessRun {
                result: ProcessResult {
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                },
                failure: Some(BridgeError::internal(error.to_string())),
            };
        }
    };
    let shared = Arc::new(Shared {
        output_count: AtomicUsize::new(0),
        output_limit,
        truncated: AtomicBool::new(false),
        failures: Mutex::new(Failures::default()),
        capture,
        stdout: Mutex::new(Vec::new()),
        stderr: Mutex::new(Vec::new()),
        stop: AtomicBool::new(false),
    });
    if let Some(mut pipe) = child.stdin.take() {
        let input = stdin.unwrap_or("").as_bytes().to_vec();
        // Detached like the readers: a descendant holding stdin open must not
        // block the controller.
        thread::spawn(move || {
            let _ = pipe.write_all(&input);
        });
    }
    let (finished, readers_finished) = mpsc::channel();
    spawn_reader(child.stdout.take(), true, &shared, callback, &finished);
    spawn_reader(child.stderr.take(), false, &shared, None, &finished);
    drop(finished);

    let exited = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(error) => {
                shared.fail(BridgeError::internal(error.to_string()));
                break None;
            }
        }
        // An already observed failure is checked before the clock, so a
        // refusal is never reported as the timeout that would follow it.
        if shared.first_failure_code().is_some() {
            break None;
        }
        if started.elapsed() >= timeout {
            shared.fail(timeout_error(timeout));
            break None;
        }
        thread::sleep(Duration::from_millis(5));
    };
    // The process group is owned by this run. It is killed exactly once,
    // after a normal exit as well, so a tool child cannot keep the pipes open.
    kill_child(&mut child);
    let killed_by_controller = exited.is_none();
    let status = exited.or_else(|| reap(&mut child));
    if status.is_none() {
        shared.fail(BridgeError::internal(
            "The killed Claude Code process could not be reaped within its bound.",
        ));
    }
    let drain_deadline = Instant::now() + PIPE_DRAIN_GRACE;
    for _ in 0..2 {
        let remaining = drain_deadline.saturating_duration_since(Instant::now());
        if readers_finished.recv_timeout(remaining).is_err() {
            shared.fail(BridgeError::new(
                "claude_output_incomplete",
                format!(
                    "Claude Code's output pipes stayed open {} seconds after its process group ended.",
                    PIPE_DRAIN_GRACE.as_secs()
                ),
                "Inspect the retained output. An incomplete stream is never accepted as a delivery.",
            ));
            break;
        }
    }
    // Both readers finished or the drain bound expired. Either way this run is
    // over: a reader still waiting on a pipe an escaped descendant holds open
    // returns within one wait step instead of outliving the controller.
    shared.stop.store(true, Ordering::SeqCst);
    if let Some(capture) = &shared.capture {
        capture.close();
    }
    // Reaching the time bound while an earlier failure was being terminated
    // is recorded beside that failure, never in its place.
    if shared
        .first_failure_code()
        .is_some_and(|code| code != "claude_timeout")
        && started.elapsed() >= timeout
    {
        shared.fail(timeout_error(timeout));
    }
    let exit_code = status.and_then(|status| status.code());
    let (failure, secondary_failures) = {
        let mut failures = evidence::locked(&shared.failures);
        (
            failures.first.take(),
            std::mem::take(&mut failures.secondary),
        )
    };
    if let Some(capture) = &shared.capture {
        capture.observe(ProcessObservation {
            launch: "launched",
            exit_code,
            signal: status.and_then(|status| status.signal()),
            killed_by_controller,
            truncated: shared.truncated.load(Ordering::SeqCst),
            secondary_failures,
        });
    }
    let stdout = String::from_utf8_lossy(&evidence::locked(&shared.stdout)).into_owned();
    let stderr = String::from_utf8_lossy(&evidence::locked(&shared.stderr)).into_owned();
    ProcessRun {
        result: ProcessResult {
            stdout,
            stderr,
            exit_code,
        },
        failure,
    }
}

/// The shared runner against real local processes. No model is invoked.
#[cfg(test)]
mod process_tests {
    use super::super::claude::MAX_PROCESS_OUTPUT_BYTES;
    use super::*;

    fn shell(
        script: &str,
        timeout: Duration,
        callback: Option<StdoutCallback>,
        output_limit: usize,
    ) -> (ProcessRun, Duration) {
        let started = Instant::now();
        let run = run_process_with_limit(
            Path::new("/bin/sh"),
            &["-c".to_owned(), script.to_owned()],
            None,
            timeout,
            None,
            &BTreeMap::from([("PATH".to_owned(), "/usr/bin:/bin".to_owned())]),
            callback,
            output_limit,
            None,
        );
        (run, started.elapsed())
    }

    fn recording() -> (Arc<Mutex<Vec<String>>>, StdoutCallback) {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&lines);
        let callback: StdoutCallback = Box::new(move |line: &str| {
            sink.lock().unwrap().push(line.to_owned());
            Ok(())
        });
        (lines, callback)
    }

    /// The defect Root reproduced: the euro sign's first byte arrives in its
    /// own write, and chunk-wise decoding handed the parser three replacement
    /// characters. A split write must parse exactly like one write.
    #[test]
    fn a_character_split_across_writes_reaches_the_parser_whole() {
        let mut observed = Vec::new();
        for script in [
            r"printf '\342'; /bin/sleep 0.3; printf '\202\254\n'",
            r"printf '\342\202\254\n'",
        ] {
            let (lines, callback) = recording();
            let (run, _) = shell(
                script,
                Duration::from_secs(20),
                Some(callback),
                MAX_PROCESS_OUTPUT_BYTES,
            );
            let result = run.into_result().expect("the process succeeds");
            assert_eq!(result.stdout.as_bytes(), [0xE2, 0x82, 0xAC, b'\n']);
            observed.push(lines.lock().unwrap().clone());
        }
        assert_eq!(observed[0], vec!["€".to_owned()], "split writes");
        assert_eq!(observed[0], observed[1], "split and whole writes differ");
    }

    /// A guard refusal is the first failure. The process then sleeps far past
    /// the time bound, but it is killed at once, the run returns bounded, and
    /// the refused line and everything before it survive with the refusal.
    #[test]
    fn a_guard_refusal_stays_first_and_keeps_the_output_it_refused() {
        let callback: StdoutCallback = Box::new(|line: &str| {
            if line == "refused" {
                Err(BridgeError::new("model_mismatch", "refused line", "reject"))
            } else {
                Ok(())
            }
        });
        let (run, elapsed) = shell(
            r"printf 'accepted\nrefused\n'; /bin/sleep 30",
            Duration::from_secs(1),
            Some(callback),
            MAX_PROCESS_OUTPUT_BYTES,
        );
        assert_eq!(
            run.failure.as_ref().map(|error| error.code.as_str()),
            Some("model_mismatch")
        );
        assert_eq!(run.result.stdout, "accepted\nrefused\n");
        assert!(
            elapsed < Duration::from_secs(10),
            "the run waited {elapsed:?}"
        );
    }

    /// A timeout returns the output the process flushed before it.
    #[test]
    fn a_timeout_keeps_the_flushed_prefix() {
        let (run, elapsed) = shell(
            r"printf 'visible prefix\n'; printf 'to stderr' >&2; /bin/sleep 30",
            Duration::from_secs(1),
            None,
            MAX_PROCESS_OUTPUT_BYTES,
        );
        assert_eq!(
            run.failure.as_ref().map(|error| error.code.as_str()),
            Some("claude_timeout")
        );
        assert_eq!(run.result.stdout, "visible prefix\n");
        assert_eq!(run.result.stderr, "to stderr");
        assert!(
            elapsed < Duration::from_secs(10),
            "the run waited {elapsed:?}"
        );
    }

    /// Both streams share one bound. The chunk that reaches it keeps its
    /// prefix, so exactly the bound is retained, never more and never less.
    ///
    /// Each stream writes less than the bound and its own distinguishable
    /// byte, so reaching the bound is only possible by retaining both, and each
    /// retained file must still be a prefix of exactly one stream. A runner
    /// that retained one stream only, or interleaved them, cannot pass.
    #[test]
    fn combined_output_keeps_exactly_the_bound_across_both_streams() {
        let limit = 100_000;
        let per_stream = 60_000;
        let (run, _) = shell(
            "/bin/dd if=/dev/zero bs=1000 count=60 2>/dev/null | /usr/bin/tr '\\0' 'o' & \
             (/bin/dd if=/dev/zero bs=1000 count=60 2>/dev/null | /usr/bin/tr '\\0' 'e') 1>&2; \
             wait",
            Duration::from_secs(20),
            None,
            limit,
        );
        assert_eq!(
            run.failure.as_ref().map(|error| error.code.as_str()),
            Some("claude_output_too_large")
        );
        let stdout = run.result.stdout.as_bytes();
        let stderr = run.result.stderr.as_bytes();
        assert_eq!(stdout.len() + stderr.len(), limit);
        assert!(
            !stdout.is_empty() && !stderr.is_empty(),
            "one stream retained nothing: {} and {} bytes",
            stdout.len(),
            stderr.len()
        );
        assert!(stdout.len() <= per_stream && stderr.len() <= per_stream);
        assert!(
            stdout.iter().all(|byte| *byte == b'o'),
            "stdout is not a prefix of its own stream"
        );
        assert!(
            stderr.iter().all(|byte| *byte == b'e'),
            "stderr is not a prefix of its own stream"
        );
    }
}
