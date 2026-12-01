mod fixtures;
mod layer_a;
mod layer_b;
mod layer_c;
mod layer_d;
mod layer_e;
mod layer_f;
mod oracles;
mod simulation;

use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
use tempfile::TempDir;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const DEFAULT_SEED: u64 = 20261201;

fn at<'a>(value: &'a Value, pointer: &str) -> &'a Value {
    value.pointer(pointer).unwrap_or(&Value::Null)
}

fn set_field(value: &mut Value, key: &str, field: Value) {
    #[allow(
        clippy::indexing_slicing,
        reason = "gate-owned object fixtures and their string keys"
    )]
    {
        value[key] = field;
    }
}

#[derive(Default, Serialize)]
struct Checks {
    checks: usize,
    failures: Vec<Value>,
    details: Value,
}

impl Checks {
    fn check(&mut self, condition: bool, invariant: &str, counterexample: impl FnOnce() -> Value) {
        self.checks += 1;
        if !condition {
            self.failures.push(json!({
                "outcome":"falsified_honest", "invariant":invariant,
                "counterexample":counterexample(),
            }));
        }
    }
}

#[derive(Debug)]
struct Options {
    mode: String,
    layer: Option<char>,
    seed: u64,
    cases: u32,
    bin: Option<PathBuf>,
    repo: PathBuf,
    arena: Option<PathBuf>,
}

impl Options {
    fn parse() -> Result<Self> {
        let mut options = Self {
            mode: "fast".into(),
            layer: None,
            seed: DEFAULT_SEED,
            cases: 1000,
            bin: None,
            repo: PathBuf::from("v2"),
            arena: None,
        };
        let mut args = env::args_os().skip(1);
        let mut seen = std::collections::BTreeSet::new();
        while let Some(flag) = args.next() {
            let flag = flag.to_str().ok_or("expected UTF-8 option name")?;
            if !seen.insert(flag.to_owned()) {
                return Err(format!("duplicate option {flag}").into());
            }
            if flag == "--json" {
                continue;
            }
            let value = args
                .next()
                .ok_or_else(|| format!("missing value for {flag}"))?;
            let string = || value.to_str().ok_or("expected UTF-8 option value");
            match flag {
                "--mode" => match string()? {
                    "fast" | "full" => options.mode = string()?.into(),
                    _ => return Err("--mode expects fast or full".into()),
                },
                "--layer" => {
                    let name = string()?;
                    options.layer = name
                        .chars()
                        .next()
                        .filter(|c| name.len() == 1 && ('a'..='f').contains(c));
                    if options.layer.is_none() {
                        return Err("--layer expects a, b, c, d, e or f".into());
                    }
                }
                "--seed" => options.seed = string()?.parse()?,
                "--cases" => options.cases = string()?.parse()?,
                "--scalens-bin" => options.bin = Some(value.into()),
                "--repo-root" => options.repo = value.into(),
                "--arena-dir" => options.arena = Some(value.into()),
                _ => return Err(format!("unknown option {flag}").into()),
            }
        }
        if options.cases == 0 {
            return Err("--cases must be positive".into());
        }
        Ok(options)
    }
}

struct Context {
    seed: u64,
    cases: u32,
    bin: PathBuf,
    repo: PathBuf,
    scratch: Option<TempDir>,
}

impl Context {
    fn scratch(&self) -> Result<&Path> {
        self.scratch
            .as_ref()
            .map(TempDir::path)
            .ok_or_else(|| "selected layer requires scratch".into())
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn cargo(repo: &Path) -> Command {
    let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(repo);
    command
}

fn workspace_files(root: &Path) -> Result<Vec<PathBuf>> {
    fn visit(base: &Path, path: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
        let kind = fs::symlink_metadata(base.join(path))?.file_type();
        if kind.is_dir() {
            for entry in fs::read_dir(base.join(path))? {
                visit(base, &path.join(entry?.file_name()), files)?;
            }
        } else if kind.is_file() {
            files.push(path.into());
        } else {
            return Err(format!("expected regular workspace files at {}", path.display()).into());
        }
        Ok(())
    }
    let mut files = Vec::new();
    for path in ["Cargo.toml", "Cargo.lock", "clippy.toml", "crates"] {
        visit(root, Path::new(path), &mut files)?;
    }
    files.sort();
    Ok(files)
}

fn workspace_digest(repo: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    for path in workspace_files(repo)? {
        let name = path.to_str().ok_or("non-UTF-8 workspace path")?;
        hash.update(name.as_bytes());
        hash.update([0]);
        hash.update(Sha256::digest(fs::read(repo.join(&path))?));
    }
    Ok(format!("{:x}", hash.finalize()))
}

#[allow(
    clippy::too_many_lines,
    reason = "the resource ownership and exit status reducer form one CLI transaction"
)]
fn run(opts: Options) -> Result<(u8, Value)> {
    let selected: Vec<_> = opts.layer.map_or_else(
        || ('a'..=if opts.mode == "full" { 'f' } else { 'e' }).collect(),
        |layer| vec![layer],
    );
    let need_repo = selected.iter().any(|c| matches!(c, 'a' | 'f'));
    let need_bin = selected.iter().any(|c| matches!(c, 'c' | 'e' | 'f'));
    let need_scratch = selected.iter().any(|c| matches!(c, 'a' | 'c' | 'e' | 'f'));
    let repo = if need_repo || opts.repo.is_dir() {
        opts.repo.canonicalize()?
    } else {
        opts.repo
    };
    let input_hash = need_repo.then(|| workspace_digest(&repo)).transpose()?;
    let (bin, binary_hash) = if need_bin {
        let candidate = opts.bin.map_or_else(
            || Ok::<_, std::io::Error>(env::current_exe()?.with_file_name("scalens-v2")),
            Ok,
        )?;
        let bin = candidate.canonicalize()?;
        let help = Command::new(&bin).arg("--help").output()?;
        if !help.status.success()
            || !std::str::from_utf8(&help.stdout)?.contains("attempt start --state-dir")
        {
            return Err("--scalens-bin did not run successfully with --help".into());
        }
        let hash = digest(&fs::read(&bin)?);
        (bin, Some(hash))
    } else {
        (PathBuf::new(), None)
    };
    let scratch = if need_scratch {
        let mut builder = tempfile::Builder::new();
        builder.prefix("scalens-gate-");
        let base = opts.arena.unwrap_or_else(env::temp_dir).canonicalize()?;
        if base.starts_with(&repo) {
            return Err("--arena-dir must be outside --repo-root".into());
        }
        Some(builder.tempdir_in(base)?)
    } else {
        None
    };
    let context = Context {
        seed: opts.seed,
        cases: opts.cases,
        bin,
        repo,
        scratch,
    };
    let mut layers = serde_json::Map::new();
    let mut code = 0;
    for layer in selected {
        let result = match layer {
            'a' => layer_a::run(&context),
            'b' => layer_b::run(&context),
            'c' => layer_c::run(&context),
            'd' => Ok(layer_d::run()),
            'e' => layer_e::run(&context),
            'f' => layer_f::run(&context),
            unexpected => Err(format!("unknown layer {unexpected}").into()),
        };
        let key = layer.to_ascii_uppercase().to_string();
        match result {
            Ok(checks) => {
                let passed = checks.failures.is_empty();
                if !passed {
                    code = code.max(1);
                }
                layers.insert(key, json!({"passed":passed, "report":checks}));
            }
            Err(error) => {
                code = 2;
                layers.insert(
                    key,
                    json!({"passed":false, "setup_error":error.to_string()}),
                );
            }
        }
    }
    if let Some(scratch) = context.scratch {
        scratch.close()?;
    }
    Ok((
        code,
        json!({
            "version":1, "passed":code == 0, "exit_code":code, "mode":opts.mode,
            "seed":opts.seed, "cases":opts.cases, "input_sha256":input_hash, "scalens_bin_sha256":binary_hash,
            "layers":layers,
        }),
    ))
}

fn main() -> ExitCode {
    let compact = env::args_os().any(|arg| arg == "--json");
    let (code, verdict) = match Options::parse().and_then(run) {
        Ok(result) => result,
        Err(error) => (
            2,
            json!({"version":1,"passed":false,"exit_code":2,"setup_error":error.to_string()}),
        ),
    };
    if compact {
        println!("{verdict}");
    } else {
        println!("{verdict:#}");
    }
    ExitCode::from(code)
}
