//! Harness families: the Claude Code, Codex and OpenCode command lines,
//! observed at dispatch instead of pinned.
//!
//! These CLIs update themselves, and the user updates them on purpose.  A
//! route therefore binds a harness *family*, never a release.  The family is
//! data (`harnessFamilies` in the shipped route manifest, embedded here at
//! build time): where its entry point lives, how its release is read, which
//! probe commands list its options, which capabilities each adapter requires
//! and which optional ones it uses when a binary offers them.
//!
//! [`Family::observe`] resolves the real native executable behind an entry
//! point (never a script), hashes it, reads its release and runs the
//! capability probes (`--help` listings: no token, no network).  Probe results
//! are cached per executable digest under the bridge state in `0600` files.
//! A missing required capability, an unresolvable executable, an unreadable
//! release or a failed probe refuses before anything is spawned, with a typed
//! [`HarnessError`] naming what is missing.  A release never observed before
//! is allowed and reported as `first_observation: true`; Root reviews it
//! through `scalens harness status`.
//!
//! Capabilities narrow or bound what an adapter does.  An option that would
//! widen authority is never a capability, whatever a CLI offers: see
//! [`refused_options`].

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use thiserror::Error;

use crate::worker::process;

/// The Claude Code CLI behind the Opus bridge.
pub const CLAUDE_CODE: &str = "claude-code";
/// The Codex CLI behind the Luna runner.
pub const CODEX_CLI: &str = "codex-cli";
/// The OpenCode CLI behind the durable OpenCode runner.
pub const OPENCODE_CLI: &str = "opencode-cli";
/// Every family the code launches.  A route manifest must declare each.
pub const FAMILIES: [&str; 3] = [CLAUDE_CODE, CODEX_CLI, OPENCODE_CLI];

const RECORDED_TRANSCRIPTS: &str =
    include_str!("../../../plugins/scalens/assets/recorded-transcripts.json");

#[derive(Deserialize)]
struct TranscriptIndex {
    schema_version: u32,
    transcripts: Vec<TranscriptIdentity>,
}

#[derive(Deserialize)]
struct TranscriptIdentity {
    family: String,
    release: String,
}

/// Whether the shipped index has a recorded CLI transcript for this release.
pub fn transcript_recorded(family: &str, release: &str) -> bool {
    static RECORDED: OnceLock<BTreeSet<(String, String)>> = OnceLock::new();
    RECORDED
        .get_or_init(|| {
            let index: TranscriptIndex = serde_json::from_str(RECORDED_TRANSCRIPTS)
                .expect("the shipped transcript index is valid JSON");
            assert_eq!(index.schema_version, 1, "shipped transcript index schema");
            index
                .transcripts
                .into_iter()
                .map(|entry| (entry.family, entry.release))
                .collect()
        })
        .contains(&(family.to_owned(), release.to_owned()))
}

/// Directory under the bridge state that holds one observation per digest.
pub const STATE_DIRECTORY: &str = "harness";

/// Codex optional capabilities with this prefix name one host feature the
/// Luna runner turns off with `--disable <feature>` when the binary lists it.
/// Turning a feature off only narrows the Worker's tool surface.
pub const DISABLE_FEATURE_PREFIX: &str = "disable-feature.";

/// Capability IDs the Claude Code adapter's argv builders use.
pub mod claude {
    pub const PRINT: &str = "print";
    pub const SAFE_MODE: &str = "safe-mode";
    pub const NO_CHROME: &str = "no-chrome";
    pub const STRICT_MCP_CONFIG: &str = "strict-mcp-config";
    pub const MCP_CONFIG: &str = "mcp-config";
    pub const SETTINGS: &str = "settings";
    pub const PROMPT_SUGGESTIONS: &str = "prompt-suggestions";
    pub const TOOLS: &str = "tools";
    pub const PERMISSION_MODE_DONT_ASK: &str = "permission-mode-dont-ask";
    pub const MODEL: &str = "model";
    pub const EFFORT: &str = "effort";
    pub const OUTPUT_STREAM_JSON: &str = "output-format-stream-json";
    pub const VERBOSE: &str = "verbose";
    pub const APPEND_SYSTEM_PROMPT: &str = "append-system-prompt";
    pub const NAME: &str = "name";
    pub const ADD_DIR: &str = "add-dir";
    pub const RESUME: &str = "resume";
    pub const SESSION_ID: &str = "session-id";
    pub const NO_SESSION_PERSISTENCE: &str = "no-session-persistence";
    pub const AUTH: &str = "auth";
    /// Optional: move per-machine system prompt sections (cwd, git status)
    /// into the first user message, so delegations in different worktrees
    /// share one cacheable system prompt.
    pub const EXCLUDE_DYNAMIC_SYSTEM_PROMPT: &str = "exclude-dynamic-system-prompt-sections";
    /// Optional: nobody answers a permission prompt in print mode; anything
    /// that would prompt is denied at once instead of waiting for a host.
    pub const PERMISSION_PROMPTS_NONE: &str = "permission-prompts-none";

    pub const REQUIRED: &[&str] = &[
        PRINT,
        SAFE_MODE,
        NO_CHROME,
        STRICT_MCP_CONFIG,
        MCP_CONFIG,
        SETTINGS,
        PROMPT_SUGGESTIONS,
        TOOLS,
        PERMISSION_MODE_DONT_ASK,
        MODEL,
        EFFORT,
        OUTPUT_STREAM_JSON,
        VERBOSE,
        APPEND_SYSTEM_PROMPT,
        NAME,
        ADD_DIR,
        RESUME,
        SESSION_ID,
        NO_SESSION_PERSISTENCE,
        AUTH,
    ];
    pub const OPTIONAL: &[&str] = &[EXCLUDE_DYNAMIC_SYSTEM_PROMPT, PERMISSION_PROMPTS_NONE];
}

/// Capability IDs the Codex Luna runner's argv builders use.
pub mod codex {
    pub const EXEC: &str = "exec";
    pub const LOGIN_STATUS: &str = "login-status";
    pub const DEBUG_MODELS_BUNDLED: &str = "debug-models-bundled";
    pub const EXEC_MODEL: &str = "exec.model";
    pub const EXEC_CONFIG: &str = "exec.config";
    pub const EXEC_SANDBOX_READ_ONLY: &str = "exec.sandbox-read-only";
    pub const EXEC_IGNORE_USER_CONFIG: &str = "exec.ignore-user-config";
    pub const EXEC_IGNORE_RULES: &str = "exec.ignore-rules";
    pub const EXEC_OUTPUT_SCHEMA: &str = "exec.output-schema";
    pub const EXEC_OUTPUT_LAST_MESSAGE: &str = "exec.output-last-message";
    pub const EXEC_JSON: &str = "exec.json";
    pub const EXEC_CD: &str = "exec.cd";
    pub const EXEC_SKIP_GIT_REPO_CHECK: &str = "exec.skip-git-repo-check";
    /// Optional: `--disable <feature>`, the gate for every
    /// `disable-feature.*` capability.
    pub const EXEC_DISABLE: &str = "exec.disable";

    pub const REQUIRED: &[&str] = &[
        EXEC,
        LOGIN_STATUS,
        DEBUG_MODELS_BUNDLED,
        EXEC_MODEL,
        EXEC_CONFIG,
        EXEC_SANDBOX_READ_ONLY,
        EXEC_IGNORE_USER_CONFIG,
        EXEC_IGNORE_RULES,
        EXEC_OUTPUT_SCHEMA,
        EXEC_OUTPUT_LAST_MESSAGE,
        EXEC_JSON,
        EXEC_CD,
        EXEC_SKIP_GIT_REPO_CHECK,
    ];
    pub const OPTIONAL: &[&str] = &[EXEC_DISABLE];
}

/// Capability IDs the durable OpenCode runner's argv builders use.
pub mod opencode {
    pub const RUN: &str = "run";
    pub const MODELS: &str = "models";
    pub const RUN_SESSION: &str = "run.session";
    pub const RUN_FORMAT_JSON: &str = "run.format-json";
    pub const RUN_MODEL: &str = "run.model";
    pub const RUN_AGENT: &str = "run.agent";
    /// Optional: a separate `--variant` flag.
    pub const RUN_VARIANT: &str = "run.variant";
    /// Optional: the variant carried as `provider/model#variant`.
    pub const RUN_MODEL_VARIANT_SUFFIX: &str = "run.model-variant-suffix";
    /// Optional: run on a private server started by the observed binary
    /// instead of a background service another release may have started.
    pub const RUN_STANDALONE: &str = "run.standalone";
    /// Optional: inspect the effective OpenCode configuration without a model call.
    pub const DEBUG_CONFIG: &str = "debug.config";

    pub const REQUIRED: &[&str] = &[
        RUN,
        MODELS,
        RUN_SESSION,
        RUN_FORMAT_JSON,
        RUN_MODEL,
        RUN_AGENT,
    ];
    pub const OPTIONAL: &[&str] = &[
        RUN_VARIANT,
        RUN_MODEL_VARIANT_SUFFIX,
        RUN_STANDALONE,
        DEBUG_CONFIG,
    ];
}

/// The connector that owns each family.
fn connector_of(family: &str) -> Option<&'static str> {
    match family {
        CLAUDE_CODE => Some("scalens opus"),
        CODEX_CLI => Some("scalens worker luna"),
        OPENCODE_CLI => Some("scalens worker opencode"),
        _ => None,
    }
}

/// Capabilities the adapter of `family` requires.
pub fn code_required(family: &str) -> &'static [&'static str] {
    match family {
        CLAUDE_CODE => claude::REQUIRED,
        CODEX_CLI => codex::REQUIRED,
        OPENCODE_CLI => opencode::REQUIRED,
        _ => &[],
    }
}

/// Optional capabilities the adapter of `family` knows how to use.
pub fn code_optional(family: &str) -> &'static [&'static str] {
    match family {
        CLAUDE_CODE => claude::OPTIONAL,
        CODEX_CLI => codex::OPTIONAL,
        OPENCODE_CLI => opencode::OPTIONAL,
        _ => &[],
    }
}

/// Options a family's CLI offers that widen authority, with the reason.
///
/// None of them is ever a capability: the validator refuses a manifest that
/// declares one, and `scalens harness status` lists the ones a binary offers
/// so Root sees them refused rather than silently unused.
pub fn refused_options(family: &str) -> &'static [(&'static str, &'static str)] {
    match family {
        CLAUDE_CODE => &[
            (
                "--dangerously-skip-permissions",
                "bypasses every permission check",
            ),
            (
                "--allow-dangerously-skip-permissions",
                "makes the permission bypass available to the session",
            ),
            (
                "--fallback-model",
                "silently runs another model when the requested one is unavailable",
            ),
            (
                "--bare",
                "reads only API-key or helper authentication, moving billing off the Claude.ai subscription",
            ),
            ("--betas", "beta API headers for API-key billing only"),
            ("--chrome", "drives a browser outside the sandbox"),
            (
                "--plugin-url",
                "downloads and loads a plugin from the network",
            ),
            ("--plugin-dir", "loads an unreviewed plugin into the Worker"),
            (
                "--agents",
                "defines extra agents beyond the bounded fan-out",
            ),
            (
                "--remote-control",
                "hands the session to a remote controller",
            ),
            (
                "--cloud",
                "runs the session in the cloud, outside the worktree",
            ),
            ("--teleport", "resumes a session from elsewhere"),
            (
                "--background",
                "detaches the session from the bounded controller",
            ),
            (
                "--worktree",
                "creates Git worktrees in the source repository",
            ),
        ],
        CODEX_CLI => &[
            (
                "--dangerously-bypass-approvals-and-sandbox",
                "runs commands without approvals or sandbox",
            ),
            (
                "--dangerously-bypass-hook-trust",
                "runs hooks without persisted trust",
            ),
            ("--search", "enables live web search"),
            (
                "--add-dir",
                "adds writable directories beyond the declared cell",
            ),
            ("--oss", "switches to another model provider"),
            ("--local-provider", "switches to another model provider"),
            (
                "--approve-for-me",
                "auto-approves requests under a workspace-write sandbox",
            ),
            ("--remote", "connects to a remote app server"),
            (
                "--remote-auth-token-env",
                "sends a bearer token to a remote app server",
            ),
            (
                "--worktree",
                "creates a managed Git worktree in the source repository",
            ),
            ("--enable", "turns host features on"),
        ],
        OPENCODE_CLI => &[
            (
                "--auto",
                "auto-approves permissions that are not explicitly denied",
            ),
            ("--server", "connects to an arbitrary server URL"),
            ("--continue", "continues whichever session ran last"),
        ],
        _ => &[],
    }
}

/// Listing probes allowed besides a `--help` command: they print a table and
/// start nothing.
const LISTING_PROBES: &[&[&str]] = &[&["features", "list"]];

const VERSION_TIMEOUT: Duration = Duration::from_secs(20);
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_CACHE_BYTES: u64 = 1024 * 1024;
const CACHE_SCHEMA_VERSION: u64 = 1;

/// Provider and billing overrides removed from every version or probe
/// command, so an observation never depends on a credential in scope.
const SCRUBBED_ENVIRONMENT: &[&str] = &[
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "OPENAI_API_KEY",
    "OPENAI_BASE_URL",
    "CODEX_API_KEY",
];

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum HarnessError {
    #[error("harness_family_invalid: {0}")]
    Invalid(String),
    #[error("harness_family_unknown: no harness family {0}")]
    UnknownFamily(String),
    #[error(
        "harness_executable_unresolved: {family}: {} resolves to no native executable ({reason})",
        .launcher.display()
    )]
    ExecutableUnresolved {
        family: String,
        launcher: PathBuf,
        reason: String,
    },
    #[error("harness_version_unreadable: {family}: {} ({reason})", .executable.display())]
    VersionUnreadable {
        family: String,
        executable: PathBuf,
        reason: String,
    },
    #[error("harness_probe_failed: {family} {release}: `{command}` {reason}")]
    ProbeFailed {
        family: String,
        release: String,
        command: String,
        reason: String,
    },
    #[error(
        "harness_capability_missing: {family} {release} (sha256:{sha256}) lacks {}",
        .missing.join(", ")
    )]
    CapabilityMissing {
        family: String,
        release: String,
        sha256: String,
        missing: Vec<String>,
    },
    #[error("harness_state_unavailable: {0}")]
    State(String),
}

impl HarnessError {
    /// The stable code a caller reports.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "harness_family_invalid",
            Self::UnknownFamily(_) => "harness_family_unknown",
            Self::ExecutableUnresolved { .. } => "harness_executable_unresolved",
            Self::VersionUnreadable { .. } => "harness_version_unreadable",
            Self::ProbeFailed { .. } => "harness_probe_failed",
            Self::CapabilityMissing { .. } => "harness_capability_missing",
            Self::State(_) => "harness_state_unavailable",
        }
    }
}

fn invalid(message: impl Into<String>) -> HarnessError {
    HarnessError::Invalid(message.into())
}

/// How the native executable behind an entry point is found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Resolution {
    /// The entry point, through its symbolic links, is the native executable.
    Native,
    /// An npm `bin/<name>.js` launcher runs the vendor executable of its
    /// platform package; a native launcher is its own executable.
    NpmVendor,
}

/// What one capability looks for in the output of one probe.  Every present
/// matcher must hold.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Capability {
    probe: String,
    option: Option<String>,
    entry: Option<String>,
    text: Option<String>,
}

impl Capability {
    fn parse(
        id: &str,
        value: &Value,
        probes: &BTreeMap<String, Vec<String>>,
    ) -> Result<Self, HarnessError> {
        let object = value
            .as_object()
            .ok_or_else(|| invalid(format!("capability {id} must be an object")))?;
        if let Some(unknown) = object
            .keys()
            .find(|key| !matches!(key.as_str(), "probe" | "option" | "entry" | "text" | "gain"))
        {
            return Err(invalid(format!(
                "capability {id} has unknown field {unknown}"
            )));
        }
        let field = |name: &str| -> Result<Option<String>, HarnessError> {
            match object.get(name) {
                None => Ok(None),
                Some(Value::String(text)) if !text.trim().is_empty() => Ok(Some(text.clone())),
                Some(_) => Err(invalid(format!(
                    "capability {id}.{name} must be a non-empty string"
                ))),
            }
        };
        let probe =
            field("probe")?.ok_or_else(|| invalid(format!("capability {id} names no probe")))?;
        if !probes.contains_key(&probe) {
            return Err(invalid(format!(
                "capability {id} names undeclared probe {probe}"
            )));
        }
        field("gain")?;
        let capability = Self {
            probe,
            option: field("option")?,
            entry: field("entry")?,
            text: field("text")?,
        };
        if capability.option.is_none() && capability.entry.is_none() && capability.text.is_none() {
            return Err(invalid(format!(
                "capability {id} needs an option, entry or text matcher"
            )));
        }
        if let Some(option) = &capability.option
            && !option.starts_with('-')
        {
            return Err(invalid(format!(
                "capability {id} option {option} must start with a dash"
            )));
        }
        Ok(capability)
    }

    fn present(&self, output: &str) -> bool {
        self.option
            .as_deref()
            .is_none_or(|option| option_listed(output, option))
            && self
                .entry
                .as_deref()
                .is_none_or(|entry| entry_listed(output, entry))
            && self
                .text
                .as_deref()
                .is_none_or(|text| output.contains(text))
    }

    /// `id (--flag in `cli exec --help`)`, for a refusal naming what lacks.
    fn describe(&self, id: &str, cli: &str, probe_args: &[String]) -> String {
        let what = [
            self.option.as_deref(),
            self.entry.as_deref(),
            self.text.as_deref().map(|_| "its documented value"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" + ");
        format!("{id} ({what} in `{cli} {}`)", probe_args.join(" "))
    }
}

/// Whether `option` appears in a help text as a whole option token.
fn option_listed(output: &str, option: &str) -> bool {
    let is_word = |character: char| character.is_ascii_alphanumeric() || character == '-';
    output.match_indices(option).any(|(start, _)| {
        let before = output[..start].chars().next_back();
        let after = output[start + option.len()..].chars().next();
        before.is_none_or(|character| !is_word(character))
            && after.is_none_or(|character| !is_word(character))
    })
}

/// Whether a listing has a row whose first word is `entry`, such as a
/// subcommand (`  exec   Run Codex non-interactively`) or a feature name.
fn entry_listed(output: &str, entry: &str) -> bool {
    output.lines().any(|line| {
        line.trim_start().strip_prefix(entry).is_some_and(|rest| {
            rest.chars()
                .next()
                .is_none_or(|character| character.is_whitespace() || matches!(character, ',' | '|'))
        })
    })
}

/// One harness family of the manifest.
#[derive(Clone, Debug)]
pub struct Family {
    name: String,
    connector: String,
    entry_default: String,
    entry_environment: Option<String>,
    resolution: Resolution,
    version_args: Vec<String>,
    version_pattern: Regex,
    probes: BTreeMap<String, Vec<String>>,
    required: BTreeMap<String, Capability>,
    optional: BTreeMap<String, Capability>,
    spec_digest: String,
}

impl PartialEq for Family {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.spec_digest == other.spec_digest
    }
}

impl Eq for Family {}

impl Family {
    fn parse(name: &str, value: &Value) -> Result<Self, HarnessError> {
        let object = value
            .as_object()
            .ok_or_else(|| invalid(format!("harnessFamilies.{name} must be an object")))?;
        let owner = format!("harnessFamilies.{name}");
        let expected_connector = connector_of(name).ok_or_else(|| {
            invalid(format!(
                "{owner} is not a family the code launches ({})",
                FAMILIES.join(", ")
            ))
        })?;
        let text = |object: &Map<String, Value>, field: &str, label: &str| {
            object
                .get(field)
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
                .map(str::to_owned)
                .ok_or_else(|| invalid(format!("{label}.{field} must be a non-empty string")))
        };
        let connector = text(object, "connector", &owner)?;
        if connector != expected_connector {
            return Err(invalid(format!(
                "{owner}.connector must be {expected_connector}"
            )));
        }
        let executable = object
            .get("executable")
            .and_then(Value::as_object)
            .ok_or_else(|| invalid(format!("{owner}.executable must be an object")))?;
        let entry_default = text(executable, "default", &format!("{owner}.executable"))?;
        let entry_environment = executable
            .get("environment")
            .map(|value| {
                value
                    .as_str()
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned)
                    .ok_or_else(|| {
                        invalid(format!("{owner}.executable.environment must be a string"))
                    })
            })
            .transpose()?;
        let resolution =
            match text(executable, "resolution", &format!("{owner}.executable"))?.as_str() {
                "native" => Resolution::Native,
                "npm-vendor" => Resolution::NpmVendor,
                other => {
                    return Err(invalid(format!(
                        "{owner}.executable.resolution {other} must be native or npm-vendor"
                    )));
                }
            };
        let version = object
            .get("version")
            .and_then(Value::as_object)
            .ok_or_else(|| invalid(format!("{owner}.version must be an object")))?;
        let version_args = string_list(version.get("args"), &format!("{owner}.version.args"))?;
        if version_args != ["--version"] {
            return Err(invalid(format!(
                "{owner}.version.args must be [\"--version\"]"
            )));
        }
        let pattern = text(version, "pattern", &format!("{owner}.version"))?;
        let version_pattern = Regex::new(&pattern)
            .map_err(|cause| invalid(format!("{owner}.version.pattern is invalid: {cause}")))?;
        if version_pattern.captures_len() != 2 {
            return Err(invalid(format!(
                "{owner}.version.pattern must capture exactly the release"
            )));
        }
        let probes = object
            .get("probes")
            .and_then(Value::as_object)
            .filter(|probes| !probes.is_empty())
            .ok_or_else(|| invalid(format!("{owner}.probes must be a non-empty object")))?
            .iter()
            .map(|(probe, args)| {
                let args = string_list(Some(args), &format!("{owner}.probes.{probe}"))?;
                validate_probe(&args)
                    .map_err(|reason| invalid(format!("{owner}.probes.{probe} {reason}")))?;
                Ok((probe.clone(), args))
            })
            .collect::<Result<BTreeMap<_, _>, HarnessError>>()?;
        let capabilities = |field: &str| -> Result<BTreeMap<String, Capability>, HarnessError> {
            object
                .get(field)
                .and_then(Value::as_object)
                .ok_or_else(|| invalid(format!("{owner}.{field} must be an object")))?
                .iter()
                .map(|(id, value)| Ok((id.clone(), Capability::parse(id, value, &probes)?)))
                .collect()
        };
        let required = capabilities("requiredCapabilities")?;
        let optional = capabilities("optionalCapabilities")?;
        if let Some(both) = required.keys().find(|id| optional.contains_key(*id)) {
            return Err(invalid(format!(
                "{owner} declares {both} both required and optional"
            )));
        }
        if let Some(missing) = code_required(name)
            .iter()
            .find(|id| !required.contains_key(**id))
        {
            return Err(invalid(format!(
                "{owner}.requiredCapabilities must declare {missing}, which the adapter uses"
            )));
        }
        let known = code_required(name)
            .iter()
            .chain(code_optional(name))
            .copied()
            .collect::<BTreeSet<_>>();
        for id in required.keys().chain(optional.keys()) {
            let feature = name == CODEX_CLI && id.starts_with(DISABLE_FEATURE_PREFIX);
            if !known.contains(id.as_str()) && !feature {
                return Err(invalid(format!(
                    "{owner} declares capability {id}, which no adapter uses"
                )));
            }
            if feature
                && !id[DISABLE_FEATURE_PREFIX.len()..]
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
            {
                return Err(invalid(format!(
                    "{owner} feature capability {id} is not a feature name"
                )));
            }
        }
        for (id, capability) in required.iter().chain(&optional) {
            if let Some((option, reason)) = refused_options(name)
                .iter()
                .find(|(option, _)| capability.option.as_deref() == Some(*option))
            {
                return Err(invalid(format!(
                    "{owner} capability {id} names {option}, which is refused: {reason}"
                )));
            }
        }
        let spec_digest = hex::encode(Sha256::digest(
            serde_json::to_vec(value).map_err(|cause| invalid(cause.to_string()))?,
        ));
        Ok(Self {
            name: name.to_owned(),
            connector,
            entry_default,
            entry_environment,
            resolution,
            version_args,
            version_pattern,
            probes,
            required,
            optional,
            spec_digest,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn connector(&self) -> &str {
        &self.connector
    }

    pub fn resolution(&self) -> Resolution {
        self.resolution
    }

    /// The configured entry point: the environment override when set, else
    /// the default (`~/` is the home directory; a bare name is searched on
    /// `PATH`).  None when a bare name is on no `PATH` directory.
    pub fn entry_point(&self) -> Option<PathBuf> {
        if let Some(value) = self
            .entry_environment
            .as_deref()
            .and_then(std::env::var_os)
            .filter(|value| !value.is_empty())
        {
            return Some(PathBuf::from(value));
        }
        let default = &self.entry_default;
        if let Some(rest) = default.strip_prefix("~/") {
            return std::env::var_os("HOME").map(|home| PathBuf::from(home).join(rest));
        }
        if default.contains('/') {
            return Some(PathBuf::from(default));
        }
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|directory| directory.join(default))
            .find(|path| {
                fs::metadata(path)
                    .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            })
    }

    /// The native executable behind `launcher`, resolved without running it.
    pub fn resolve_executable(&self, launcher: &Path) -> Result<PathBuf, String> {
        match self.resolution {
            Resolution::Native => resolve_native(launcher),
            Resolution::NpmVendor => resolve_npm_vendor(launcher),
        }
    }

    /// Observe the harness behind `launcher`.
    ///
    /// Resolves and hashes the native executable, reads its release and
    /// evaluates every capability (from the per-digest cache when this spec
    /// already probed these bytes).  [`Recording::Record`] writes the
    /// observation; [`Recording::ReadOnly`] leaves the state untouched, so a
    /// status report never consumes a first observation.
    ///
    /// Error modes, all before any Worker process: an unresolvable or script
    /// executable, an unreadable release, a failed probe that a required
    /// capability depends on, a missing required capability, and an
    /// unwritable state when recording.
    pub fn observe(
        &self,
        launcher: &Path,
        state: &Path,
        recording: Recording,
    ) -> Result<Observation, HarnessError> {
        let observation = self.inspect(launcher, state, recording)?;
        if observation.required_missing.is_empty() {
            Ok(observation)
        } else {
            Err(HarnessError::CapabilityMissing {
                family: self.name.clone(),
                release: observation.release,
                sha256: observation.sha256,
                missing: observation.required_missing,
            })
        }
    }

    /// [`Family::observe`] without refusing a missing required capability:
    /// the status report shows it instead.
    pub fn inspect(
        &self,
        launcher: &Path,
        state: &Path,
        recording: Recording,
    ) -> Result<Observation, HarnessError> {
        let executable = self.resolve_executable(launcher).map_err(|reason| {
            HarnessError::ExecutableUnresolved {
                family: self.name.clone(),
                launcher: launcher.to_path_buf(),
                reason,
            }
        })?;
        let sha256 =
            sha256_stream(&executable).map_err(|reason| HarnessError::ExecutableUnresolved {
                family: self.name.clone(),
                launcher: launcher.to_path_buf(),
                reason,
            })?;
        // What runs: a native entry point runs its own resolved bytes, an npm
        // launcher runs the vendor executable it resolves the same way.
        let program = match self.resolution {
            Resolution::Native => executable.clone(),
            Resolution::NpmVendor => launcher.to_path_buf(),
        };
        let (version_output, release) = self.read_release(&program, &executable)?;
        let path = cache_path(state, &self.name, &sha256);
        let cached = read_cache(&path)
            .filter(|cache| cache.valid_for(&self.name, &sha256, &release, &self.spec_digest));
        let first_observation = !path.exists();
        let evaluation = match &cached {
            Some(cache) => cache.evaluation.clone(),
            None => self.probe(&program)?,
        };
        if let Some(failure) = evaluation.required_probe_failure.clone() {
            return Err(failure.into_error(&self.name, &release));
        }
        let observation = Observation {
            family: self.name.clone(),
            launcher: launcher.to_path_buf(),
            executable: executable.clone(),
            release: release.clone(),
            version_output,
            sha256: sha256.clone(),
            first_observation,
            required_missing: evaluation.required_missing.clone(),
            optional_present: evaluation.optional_present.clone(),
            optional_missing: evaluation.optional_missing.clone(),
            refused_offered: evaluation.refused_offered.clone(),
            probe_failures: evaluation.probe_failures.clone(),
            cached: cached.is_some(),
        };
        if recording == Recording::Record
            && (cached.is_none() || first_observation)
            && evaluation.probe_failures.is_empty()
        {
            let first_observed_at = read_cache(&path)
                .map(|cache| cache.first_observed_at)
                .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
            write_cache(
                state,
                &self.name,
                &path,
                &CacheRecord {
                    schema_version: CACHE_SCHEMA_VERSION,
                    family: self.name.clone(),
                    sha256,
                    release,
                    executable,
                    spec_digest: self.spec_digest.clone(),
                    first_observed_at,
                    evaluation,
                },
            )?;
        }
        Ok(observation)
    }

    fn read_release(
        &self,
        program: &Path,
        executable: &Path,
    ) -> Result<(String, String), HarnessError> {
        let unreadable = |reason: String| HarnessError::VersionUnreadable {
            family: self.name.clone(),
            executable: executable.to_path_buf(),
            reason,
        };
        let output = run(program, &self.version_args, VERSION_TIMEOUT).map_err(unreadable)?;
        let text = [&output.stdout, &output.stderr]
            .into_iter()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
            .find_map(|text| {
                text.lines()
                    .map(str::trim)
                    .find(|line| self.version_pattern.is_match(line))
                    .map(str::to_owned)
            })
            .ok_or_else(|| {
                unreadable(format!(
                    "`--version` printed no line matching {}",
                    self.version_pattern.as_str()
                ))
            })?;
        let release = self
            .version_pattern
            .captures(&text)
            .and_then(|captures| captures.get(1))
            .map(|release| release.as_str().to_owned())
            .filter(|release| !release.is_empty())
            .ok_or_else(|| unreadable(format!("no release in {text}")))?;
        Ok((text, release))
    }

    fn probe(&self, program: &Path) -> Result<Evaluation, HarnessError> {
        let needed = self
            .required
            .values()
            .chain(self.optional.values())
            .map(|capability| capability.probe.clone())
            .collect::<BTreeSet<_>>();
        let required_probes = self
            .required
            .values()
            .map(|capability| capability.probe.clone())
            .collect::<BTreeSet<_>>();
        let mut outputs = BTreeMap::new();
        let mut probe_failures = Vec::new();
        let mut required_probe_failure = None;
        for probe in needed {
            let args = &self.probes[&probe];
            match run(program, args, PROBE_TIMEOUT) {
                Ok(output) => {
                    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
                    text.push('\n');
                    text.push_str(&String::from_utf8_lossy(&output.stderr));
                    outputs.insert(probe, text);
                }
                Err(reason) => {
                    let command = format!("{} {}", self.cli(), args.join(" "));
                    if required_probes.contains(&probe) && required_probe_failure.is_none() {
                        required_probe_failure = Some(ProbeFailure {
                            command: command.clone(),
                            reason: reason.clone(),
                        });
                    }
                    probe_failures.push(format!("{command}: {reason}"));
                }
            }
        }
        let (_, required_missing) = partition(&self.required, &outputs);
        let (optional_present, optional_missing) = partition(&self.optional, &outputs);
        let all_output = outputs.values().cloned().collect::<Vec<_>>().join("\n");
        Ok(Evaluation {
            required_missing: required_missing
                .into_iter()
                .map(|(id, capability)| {
                    capability.describe(id, self.cli(), &self.probes[&capability.probe])
                })
                .collect(),
            optional_present: optional_present
                .into_iter()
                .map(|(id, _)| id.clone())
                .collect(),
            optional_missing: optional_missing
                .into_iter()
                .map(|(id, _)| id.clone())
                .collect(),
            refused_offered: refused_options(&self.name)
                .iter()
                .filter(|(option, _)| option_listed(&all_output, option))
                .map(|(option, _)| (*option).to_owned())
                .collect(),
            probe_failures,
            required_probe_failure,
        })
    }

    /// The command name a refusal shows: `claude`, `codex` or `opencode`.
    fn cli(&self) -> &str {
        match self.name.as_str() {
            CLAUDE_CODE => "claude",
            CODEX_CLI => "codex",
            OPENCODE_CLI => "opencode",
            other => other,
        }
    }

    /// Every capability ID this family declares, for the status report.
    pub fn capability_ids(&self) -> (Vec<&str>, Vec<&str>) {
        (
            self.required.keys().map(String::as_str).collect(),
            self.optional.keys().map(String::as_str).collect(),
        )
    }

    /// The feature an optional `disable-feature.*` capability names.
    pub fn feature_of<'a>(&self, capability: &'a str) -> Option<&'a str> {
        (self.name == CODEX_CLI)
            .then(|| capability.strip_prefix(DISABLE_FEATURE_PREFIX))
            .flatten()
    }
}

/// Split capabilities into those the probe outputs show and those they lack.
/// A capability whose probe failed is missing.
#[allow(clippy::type_complexity)]
fn partition<'a>(
    capabilities: &'a BTreeMap<String, Capability>,
    outputs: &BTreeMap<String, String>,
) -> (
    Vec<(&'a String, &'a Capability)>,
    Vec<(&'a String, &'a Capability)>,
) {
    capabilities.iter().partition(|(_, capability)| {
        outputs
            .get(&capability.probe)
            .is_some_and(|output| capability.present(output))
    })
}

fn validate_probe(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("must name at least one argument".to_owned());
    }
    let listing = LISTING_PROBES
        .iter()
        .any(|allowed| allowed.iter().copied().eq(args.iter().map(String::as_str)));
    if !listing && args.last().map(String::as_str) != Some("--help") {
        return Err("must end with --help or be an allowed listing".to_owned());
    }
    let word = |arg: &String| {
        arg == "--help"
            || (!arg.is_empty()
                && arg
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
                && !arg.starts_with('-'))
    };
    if !args.iter().all(word) {
        return Err("may contain only subcommand words and --help".to_owned());
    }
    Ok(())
}

fn string_list(value: Option<&Value>, label: &str) -> Result<Vec<String>, HarnessError> {
    value
        .and_then(Value::as_array)
        .ok_or_else(|| invalid(format!("{label} must be a list of strings")))?
        .iter()
        .map(|item| {
            item.as_str()
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| invalid(format!("{label} must be a list of non-empty strings")))
        })
        .collect()
}

/// Whether an observation is written to the state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Recording {
    /// A dispatch: the observation is recorded, so the next one is not first.
    Record,
    /// A status report, doctor line or preparation: nothing is written.
    ReadOnly,
}

/// The harness identity a receipt, job record or experience row records.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Observed {
    pub family: String,
    pub release: String,
    pub sha256: String,
    pub first_observation: bool,
}

/// What a prepared delegation seals: the release and digest observed when it
/// was prepared.  Within one cycle the dispatch must observe the same.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Seal {
    pub family: String,
    pub release: String,
    pub sha256: String,
}

/// One observation of an installed harness.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub family: String,
    pub launcher: PathBuf,
    pub executable: PathBuf,
    pub release: String,
    /// The `--version` line the release was read from.
    pub version_output: String,
    pub sha256: String,
    pub first_observation: bool,
    pub required_missing: Vec<String>,
    pub optional_present: Vec<String>,
    pub optional_missing: Vec<String>,
    pub refused_offered: Vec<String>,
    pub probe_failures: Vec<String>,
    /// The capabilities came from the per-digest cache.
    pub cached: bool,
}

impl Observation {
    /// Whether this binary offers the capability `id`.
    pub fn has(&self, id: &str) -> bool {
        self.optional_present.iter().any(|present| present == id)
    }

    pub fn observed(&self) -> Observed {
        Observed {
            family: self.family.clone(),
            release: self.release.clone(),
            sha256: self.sha256.clone(),
            first_observation: self.first_observation,
        }
    }

    /// `harness_observed` of a receipt.
    pub fn to_json(&self) -> Value {
        json!(self.observed())
    }

    pub fn seal(&self) -> Seal {
        Seal {
            family: self.family.clone(),
            release: self.release.clone(),
            sha256: self.sha256.clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct ProbeFailure {
    command: String,
    reason: String,
}

impl ProbeFailure {
    fn into_error(self, family: &str, release: &str) -> HarnessError {
        HarnessError::ProbeFailed {
            family: family.to_owned(),
            release: release.to_owned(),
            command: self.command,
            reason: self.reason,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct Evaluation {
    required_missing: Vec<String>,
    optional_present: Vec<String>,
    optional_missing: Vec<String>,
    refused_offered: Vec<String>,
    probe_failures: Vec<String>,
    required_probe_failure: Option<ProbeFailure>,
}

/// The per-digest observation file.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct CacheRecord {
    schema_version: u64,
    family: String,
    sha256: String,
    release: String,
    executable: PathBuf,
    spec_digest: String,
    first_observed_at: String,
    evaluation: Evaluation,
}

impl CacheRecord {
    fn valid_for(&self, family: &str, sha256: &str, release: &str, spec_digest: &str) -> bool {
        self.schema_version == CACHE_SCHEMA_VERSION
            && self.family == family
            && self.sha256 == sha256
            && self.release == release
            && self.spec_digest == spec_digest
            && self.evaluation.probe_failures.is_empty()
    }
}

fn cache_path(state: &Path, family: &str, sha256: &str) -> PathBuf {
    state
        .join(STATE_DIRECTORY)
        .join(family)
        .join(format!("{sha256}.json"))
}

fn read_cache(path: &Path) -> Option<CacheRecord> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > MAX_CACHE_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Write one observation atomically: directories `0700`, the file `0600`.
fn write_cache(
    state: &Path,
    family: &str,
    path: &Path,
    record: &CacheRecord,
) -> Result<(), HarnessError> {
    let failure = |what: &str, cause: std::io::Error| {
        HarnessError::State(format!("cannot {what} {}: {cause}", path.display()))
    };
    let root = state.join(STATE_DIRECTORY);
    let directory = root.join(family);
    for created in [state, root.as_path(), directory.as_path()] {
        if fs::symlink_metadata(created).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(HarnessError::State(format!(
                "{} is a symbolic link",
                created.display()
            )));
        }
    }
    fs::create_dir_all(&directory).map_err(|cause| failure("create the directory of", cause))?;
    for secured in [root.as_path(), directory.as_path()] {
        fs::set_permissions(secured, fs::Permissions::from_mode(0o700))
            .map_err(|cause| failure("secure the directory of", cause))?;
    }
    let mut temporary =
        NamedTempFile::new_in(&directory).map_err(|cause| failure("stage", cause))?;
    temporary
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|cause| failure("secure", cause))?;
    serde_json::to_writer_pretty(&mut temporary, record).map_err(|cause| {
        HarnessError::State(format!("cannot encode {}: {cause}", path.display()))
    })?;
    temporary
        .write_all(b"\n")
        .and_then(|()| temporary.flush())
        .and_then(|()| temporary.as_file().sync_all())
        .map_err(|cause| failure("write", cause))?;
    temporary
        .persist(path)
        .map_err(|cause| failure("persist", cause.error))?;
    Ok(())
}

/// Run one version or probe command; `Err` names why it did not answer.
fn run(
    program: &Path,
    args: &[String],
    timeout: Duration,
) -> Result<process::ProcessOutput, String> {
    let args = args.iter().map(OsString::from).collect::<Vec<_>>();
    let output = process::run(program, &args, &[], timeout, SCRUBBED_ENVIRONMENT)
        .map_err(|cause| cause.to_string())?;
    if output.timed_out {
        return Err(format!("timed out after {}s", timeout.as_secs()));
    }
    if output.return_code != 0 {
        return Err(format!("exited {}", output.return_code));
    }
    Ok(output)
}

/// The target triple and npm platform package the Codex launcher selects on
/// this host, exactly as `@openai/codex/bin/codex.js` maps them.
pub fn codex_vendor_target() -> Option<(&'static str, &'static str)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some(("aarch64-apple-darwin", "@openai/codex-darwin-arm64")),
        ("macos", "x86_64") => Some(("x86_64-apple-darwin", "@openai/codex-darwin-x64")),
        ("linux", "aarch64") => Some(("aarch64-unknown-linux-musl", "@openai/codex-linux-arm64")),
        ("linux", "x86_64") => Some(("x86_64-unknown-linux-musl", "@openai/codex-linux-x64")),
        _ => None,
    }
}

/// The entry point through its symbolic links, when that is a native
/// executable.  A script is never accepted: a launcher script can stay
/// byte-identical across releases, so its digest would never notice one.
pub fn resolve_native(launcher: &Path) -> Result<PathBuf, String> {
    let canonical = launcher
        .canonicalize()
        .map_err(|cause| format!("the launcher does not resolve: {cause}"))?;
    require_native(&canonical)?;
    Ok(canonical)
}

/// The native executable one npm `codex` launcher runs, resolved without
/// running anything.
///
/// An npm `bin/codex.js` launcher runs the vendor executable of the platform
/// package nested in its own `node_modules`; that is the only layout
/// followed, so a hoisted or missing platform package is unresolved rather
/// than guessed.  A launcher that is itself a native executable is its own
/// executable.
pub fn resolve_npm_vendor(launcher: &Path) -> Result<PathBuf, String> {
    let canonical = launcher
        .canonicalize()
        .map_err(|cause| format!("the launcher does not resolve: {cause}"))?;
    let is_npm_launcher = canonical.file_name().is_some_and(|name| name == "codex.js")
        && canonical
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "bin");
    let executable = if is_npm_launcher {
        let package = canonical
            .parent()
            .and_then(Path::parent)
            .ok_or("the launcher has no package root")?;
        let (triple, platform_package) =
            codex_vendor_target().ok_or("this host has no Codex platform package")?;
        package
            .join("node_modules")
            .join(platform_package)
            .join("vendor")
            .join(triple)
            .join("bin")
            .join("codex")
    } else {
        canonical
    };
    require_native(&executable)?;
    Ok(executable)
}

/// Refuse anything but a regular Mach-O (thin or universal) or ELF file.
fn require_native(executable: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(executable)
        .map_err(|cause| format!("{} is missing: {cause}", executable.display()))?;
    if !metadata.is_file() {
        return Err(format!("{} is not a regular file", executable.display()));
    }
    let mut magic = [0_u8; 4];
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(executable)
        .and_then(|mut file| file.read_exact(&mut magic))
        .map_err(|cause| format!("cannot read {}: {cause}", executable.display()))?;
    if !matches!(
        magic,
        [0xcf, 0xfa, 0xed, 0xfe]
            | [0xce, 0xfa, 0xed, 0xfe]
            | [0xca, 0xfe, 0xba, 0xbe]
            | [0x7f, b'E', b'L', b'F']
    ) {
        return Err(format!(
            "{} is not a native executable",
            executable.display()
        ));
    }
    Ok(())
}

/// Stream the SHA-256 of one executable without loading it into memory.
pub fn sha256_stream(path: &Path) -> Result<String, String> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|cause| format!("cannot read {}: {cause}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|cause| format!("cannot read {}: {cause}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// The harness families of one route manifest.
#[derive(Clone, Debug)]
pub struct Registry {
    families: BTreeMap<String, Family>,
}

impl Registry {
    /// Parse and validate `harnessFamilies`.  Every declared family must be
    /// one the code launches; [`FAMILIES`] completeness is the validator's.
    pub fn from_manifest(manifest: &Value) -> Result<Self, HarnessError> {
        let families = manifest
            .get("harnessFamilies")
            .and_then(Value::as_object)
            .filter(|families| !families.is_empty())
            .ok_or_else(|| invalid("harnessFamilies must be a non-empty object"))?
            .iter()
            .map(|(name, value)| Ok((name.clone(), Family::parse(name, value)?)))
            .collect::<Result<BTreeMap<_, _>, HarnessError>>()?;
        Ok(Self { families })
    }

    /// The families of `manifest` when it declares any, otherwise the
    /// shipped ones, so a fixture manifest keeps the shipped probes.
    pub fn for_manifest(manifest: &Value) -> Result<Self, HarnessError> {
        if manifest.get("harnessFamilies").is_some() {
            Self::from_manifest(manifest)
        } else {
            Ok(shipped().clone())
        }
    }

    pub fn family(&self, name: &str) -> Option<&Family> {
        self.families.get(name)
    }

    pub fn require(&self, name: &str) -> Result<&Family, HarnessError> {
        self.family(name)
            .ok_or_else(|| HarnessError::UnknownFamily(name.to_owned()))
    }

    pub fn families(&self) -> impl Iterator<Item = &Family> {
        self.families.values()
    }
}

/// The shipped harness families.  The shipped manifest is compiled in and
/// checked by the validator tests, so a failure here is a build defect.
pub fn shipped() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let manifest: Value = serde_json::from_str(crate::models::SHIPPED_MANIFEST)
            .expect("the shipped route manifest is JSON");
        Registry::from_manifest(&manifest).expect("the shipped harness families are valid")
    })
}

/// The read-only `scalens harness status` report.
///
/// Per family: the resolved executable, release, digest, first-observation
/// flag, missing required capabilities and the optional ones available.
/// Nothing is written, no Worker runs and no token is spent: only the
/// `--version` and probe listings run, and a cached digest skips the probes.
/// `launchers` overrides a family's configured entry point.
pub fn status_report(
    registry: &Registry,
    launchers: &BTreeMap<String, PathBuf>,
    state: &Path,
) -> Value {
    let mut overall = "green";
    let families = registry
        .families()
        .map(|family| {
            let launcher = launchers
                .get(family.name())
                .cloned()
                .or_else(|| family.entry_point());
            let (required, optional) = family.capability_ids();
            let row = match &launcher {
                None => json!({
                    "family": family.name(),
                    "connector": family.connector(),
                    "status": "red",
                    "launcher": null,
                    "error": {
                        "code": "harness_executable_unresolved",
                        "message": format!("no {} entry point is configured or on PATH", family.cli()),
                    },
                }),
                Some(launcher) => match family.inspect(launcher, state, Recording::ReadOnly) {
                    Ok(observation) => {
                        let status = if !observation.required_missing.is_empty() {
                            "red"
                        } else if observation.first_observation {
                            "amber"
                        } else {
                            "green"
                        };
                        // When a dispatch first recorded these bytes, so a
                        // reviewed release stays visible after it turns green.
                        let first_observed_at = read_cache(&cache_path(
                            state,
                            family.name(),
                            &observation.sha256,
                        ))
                        .map(|cache| cache.first_observed_at);
                        let has_transcript = transcript_recorded(family.name(), &observation.release);
                        json!({
                            "family": family.name(),
                            "connector": family.connector(),
                            "status": status,
                            "launcher": observation.launcher,
                            "executable": observation.executable,
                            "release": observation.release,
                            "transcript_recorded": has_transcript,
                            "sha256": observation.sha256,
                            "first_observation": observation.first_observation,
                            "first_observed_at": first_observed_at,
                            "required_missing": observation.required_missing,
                            "optional_available": observation.optional_present,
                            "optional_missing": observation.optional_missing,
                            "refused_offered": observation.refused_offered,
                            "probe_failures": observation.probe_failures,
                            "cached": observation.cached,
                        })
                    }
                    Err(error) => json!({
                        "family": family.name(),
                        "connector": family.connector(),
                        "status": "red",
                        "launcher": launcher,
                        "error": {"code": error.code(), "message": error.to_string()},
                    }),
                },
            };
            let mut row = row;
            row["required_capabilities"] = json!(required);
            row["optional_capabilities"] = json!(optional);
            overall = match (overall, row["status"].as_str()) {
                (_, Some("red")) | ("red", _) => "red",
                (_, Some("amber")) | ("amber", _) => "amber",
                _ => "green",
            };
            row
        })
        .collect::<Vec<_>>();
    json!({
        "schema_version": 1,
        "command": "harness.status",
        "status": overall,
        "provider_calls": 0,
        "state": state,
        "families": families,
    })
}

/// One line of a status row, for the text report and the doctor.
pub fn status_line(row: &Value) -> String {
    let family = row["family"].as_str().unwrap_or_default();
    let status = row["status"].as_str().unwrap_or_default();
    if let Some(message) = row["error"]["message"].as_str() {
        return format!("{family}: {status}: {message}");
    }
    let list = |field: &str| {
        row[field]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default()
    };
    let mut line = format!(
        "{family}: {status}: {} sha256:{} at {}",
        row["release"].as_str().unwrap_or_default(),
        row["sha256"].as_str().unwrap_or_default(),
        row["executable"].as_str().unwrap_or_default(),
    );
    if row["first_observation"] == true {
        line.push_str("; first observation, review it");
    } else if let Some(at) = row["first_observed_at"].as_str() {
        line.push_str(&format!("; first observed {at}"));
    }
    if !list("required_missing").is_empty() {
        line.push_str(&format!("; missing required: {}", list("required_missing")));
    }
    if !list("optional_available").is_empty() {
        line.push_str(&format!(
            "; optional in use: {}",
            list("optional_available")
        ));
    }
    if !list("refused_offered").is_empty() {
        line.push_str(&format!(
            "; offered and refused: {}",
            list("refused_offered")
        ));
    }
    if row["transcript_recorded"] == false {
        line.push_str("; no recorded transcript for this release");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_and_entries_match_whole_tokens_only() {
        let help = "  -p, --print            Print\n  --model <model>  Model\n  --no-session-persistence  x\nCommands:\n  exec        Run\n  plugin|plugins  Manage\n";
        assert!(option_listed(help, "--print"));
        assert!(option_listed(help, "--model"));
        assert!(!option_listed(help, "--mode"));
        assert!(!option_listed(help, "--session"));
        assert!(option_listed(help, "-p"));
        assert!(entry_listed(help, "exec"));
        assert!(entry_listed(help, "plugin"));
        assert!(!entry_listed(help, "exe"));
        assert!(!entry_listed(help, "Run"));
    }

    #[test]
    fn a_probe_may_only_list_help_or_an_allowed_table() {
        let args = |values: &[&str]| {
            values
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<Vec<_>>()
        };
        assert!(validate_probe(&args(&["--help"])).is_ok());
        assert!(validate_probe(&args(&["exec", "--help"])).is_ok());
        assert!(validate_probe(&args(&["features", "list"])).is_ok());
        for refused in [
            &["exec"][..],
            &["exec", "hello", "--help", "x"][..],
            &["exec", "--model", "--help"][..],
            &["exec", "Say hi", "--help"][..],
            &[][..],
        ] {
            assert!(validate_probe(&args(refused)).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn the_shipped_families_declare_every_adapter_capability() {
        for family in FAMILIES {
            let spec = shipped().require(family).expect("shipped family");
            assert_eq!(spec.connector(), connector_of(family).unwrap());
            let (required, _) = spec.capability_ids();
            for id in code_required(family) {
                assert!(required.contains(id), "{family} {id}");
            }
        }
    }
}
