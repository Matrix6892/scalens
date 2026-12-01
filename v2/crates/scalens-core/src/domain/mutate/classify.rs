use super::{MutantVariant, VariantRun};
use serde::{Deserialize, Serialize, de::IgnoredAny};
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct GateVerdict {
    version: u32,
    passed: bool,
    exit_code: i32,
    setup_error: Option<String>,
    layers: Option<BTreeMap<String, GateLayer>>,
}

#[derive(Deserialize)]
struct GateLayer {
    passed: bool,
    setup_error: Option<String>,
    report: Option<GateReport>,
}

#[derive(Deserialize)]
struct GateReport {
    failures: Vec<GateFailure>,
}

#[derive(Deserialize)]
struct GateFailure {
    outcome: String,
}

pub fn extract_gate_verdict(stdout: &str) -> Option<GateVerdict> {
    let cleaned = stdout.contains('\x1b').then(|| strip_ansi(stdout));
    let stdout = cleaned.as_deref().unwrap_or(stdout);
    std::iter::once(stdout)
        .chain(
            stdout
                .match_indices('\n')
                .map(|(offset, _)| &stdout[offset + 1..]),
        )
        .find_map(|tail| {
            let tail = tail.trim_start_matches([' ', '\t', '\r']);
            if !tail.starts_with('{') {
                return None;
            }
            let verdict = serde_json::Deserializer::from_str(tail)
                .into_iter::<GateVerdict>()
                .next()?
                .ok()?;
            (verdict.version == 1 && (verdict.setup_error.is_some() || verdict.layers.is_some()))
                .then_some(verdict)
        })
}

impl GateVerdict {
    fn setup_error(&self, exit: i32) -> Option<String> {
        let layers = self.layers.iter().flat_map(|layers| layers.values());
        if let Some(error) = self
            .setup_error
            .as_ref()
            .or_else(|| layers.clone().find_map(|layer| layer.setup_error.as_ref()))
        {
            return Some(error.clone());
        }
        match (exit, self.exit_code, self.passed) {
            (0, 0, true) => None,
            (1, 1, false)
                if layers
                    .filter(|layer| !layer.passed)
                    .filter_map(|layer| layer.report.as_ref())
                    .flat_map(|report| &report.failures)
                    .any(|failure| failure.outcome == "falsified_honest") =>
            {
                None
            }
            _ => Some("scalens-gate did not report a matching, witnessed verdict".into()),
        }
    }
}

pub fn gate_setup_error(exit: i32, stdout: &str) -> Option<String> {
    extract_gate_verdict(stdout)?.setup_error(exit)
}

#[derive(Deserialize)]
struct CargoMessage {
    reason: String,
    message: CargoDiagnostic,
}

#[derive(Deserialize)]
struct CargoDiagnostic {
    level: String,
}

#[derive(Deserialize)]
struct RustcMessage {
    level: String,
    #[serde(rename = "$message_type")]
    message_type: Option<String>,
    spans: Option<Vec<IgnoredAny>>,
    rendered: Option<String>,
}

fn strip_ansi(s: &str) -> String {
    let mut stripped = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        match (ch, chars.peek()) {
            ('\x1b', Some('[')) => {
                chars.next();
                chars.by_ref().find(|ch| ('\x40'..='\x7e').contains(ch));
            }
            ('\x1b', Some(']')) => {
                chars.next();
                while let Some(ch) = chars.next() {
                    if ch == '\x07' || (ch == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => stripped.push(ch),
        }
    }
    stripped
}

fn uncaptured_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .scan(false, |captured, line| {
            if line.starts_with("---- ") {
                *captured = line.ends_with(" stdout ----") || line.ends_with(" stderr ----");
                return Some(None);
            }
            if line == "failures:" || line.starts_with("test result: ") {
                *captured = false;
            }
            Some((!*captured).then_some(line))
        })
        .flatten()
}

fn compile_error(stdout: &str, stderr: &str) -> bool {
    let mut lines = uncaptured_lines(stdout).chain(uncaptured_lines(stderr));
    let test_failed = uncaptured_lines(stdout)
        .chain(uncaptured_lines(stderr))
        .any(|line| line.starts_with("test result: FAILED."));
    lines.any(|line| {
        line.starts_with("error: could not compile `")
            || line
                .strip_prefix("error: aborting due to ")
                .is_some_and(|tail| {
                    let count = tail.bytes().take_while(u8::is_ascii_digit).count();
                    count > 0 && tail[count..].starts_with(" previous error")
                })
            || serde_json::from_str::<CargoMessage>(line)
                .is_ok_and(|msg| msg.reason == "compiler-message" && msg.message.level == "error")
            || serde_json::from_str::<RustcMessage>(line).is_ok_and(|msg| {
                msg.level == "error"
                    && (msg.message_type.as_deref() == Some("diagnostic")
                        || (msg.spans.is_some() && msg.rendered.is_some()))
            })
            || (!test_failed
                && line.strip_prefix("error[E").is_some_and(|tail| {
                    let bytes = tail.as_bytes();
                    bytes
                        .get(..4)
                        .is_some_and(|code| code.iter().all(u8::is_ascii_digit))
                        && bytes.get(4..7) == Some(b"]: ")
                }))
    })
}

#[derive(PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum VariantStatus {
    Detected,
    Missed,
    CompileError,
    #[serde(skip)]
    SetupError(String),
}

pub(super) fn classify(
    variant: &MutantVariant,
    run: &VariantRun,
    expected: Option<&str>,
    structured_gate: bool,
) -> VariantStatus {
    let verdict = extract_gate_verdict(&run.stdout);
    if let Some(verdict) = &verdict {
        if let Some(error) = verdict.setup_error(run.exit_code) {
            return VariantStatus::SetupError(error);
        }
    } else if structured_gate {
        return VariantStatus::SetupError(
            "structured gate checker produced unreadable verdict".into(),
        );
    }
    if matches!(run.exit_code, 0 | 126 | 127) {
        return VariantStatus::Missed;
    }
    let stdout = strip_ansi(&run.stdout);
    let stderr = strip_ansi(&run.stderr);
    if verdict.is_none() && !variant.allow_compile_error && compile_error(&stdout, &stderr) {
        return VariantStatus::CompileError;
    }
    if [expected, variant.expect_failure_contains.as_deref()]
        .into_iter()
        .flatten()
        .all(|signal| stdout.contains(signal) || stderr.contains(signal))
    {
        VariantStatus::Detected
    } else {
        VariantStatus::Missed
    }
}
