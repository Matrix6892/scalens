# fplint-kit v0.3.1

`fplint` (crate 0.3.1) checks Rust code with Clippy and a zero-dependency source scanner. It prints a location, principle and suggested fix for each finding. The map command prints type and function signatures for quick navigation.

Build with `cargo build --release --locked --manifest-path fplint/Cargo.toml`. For project setup and upgrades, see [INSTALL.md](INSTALL.md). Run the installed binary from the Rust project root.

```sh
fplint --map src/domain
fplint --no-clippy --changed --base HEAD
fplint --pure domain src -- --manifest-path Cargo.toml
```

| Principle | Checks and intent |
| --- | --- |
| P1 | Finish every contract. Clippy flags `todo!` and `unimplemented!`. |
| P2 | Return failures as values. Check panics, unwraps, indexing and discarded results. |
| P3 | Represent valid states with types. Check excess flags, untyped containers in pure paths and deserialization that bypasses validation. |
| P4 | Use checked numeric conversions and appropriate float comparisons. |
| P5 | Give state an owner. Check shared mutation, unsafe code and borrowed fields. |
| P6 | Pass effects into pure modules. The source scanner flags recognized I/O, clock and randomness APIs. |
| P7 | Keep files, functions and iterator chains small enough to read as a unit. |

| Option | Behavior |
| --- | --- |
| `--map [paths…]` | Show declarations. An empty map succeeds. Missing input reports its path. |
| `--changed`, `--base REF` | Limit source findings to modified and untracked Rust files relative to REF (default HEAD). Clippy still builds the requested Cargo targets. |
| `--allow-full-scan` | With `--changed`, permit scanning all selected roots if Git cannot determine the scope. Prints the reason on stderr. |
| `--no-clippy` | Run just the source checks. |
| `--pure NAME` | Select a pure module or directory. Repeat for multiple names. Defaults to domain and core. |
| `--chain N`, `--max-lines N` | Chain adapter limit (4) and non-test code lines per file (350, 0 disables). |
| `--limit N` | Cap printed findings (25, 0 prints all). |
| `--` | Forward remaining arguments to Cargo. |
| `-h`, `--help` | Print usage. |

Exit **0** means clean or map completed, **1** means findings, denied lints or compiler errors, and **2** means invalid arguments, incomplete input or tool failure. An ordinary compiler warning alone permits exit 0.

Source rules operate on tokens and skip recognized test items. To document an exception, put `// fplint: allow(rule): reason` on the finding line or directly above it. Run the project's behavior tests separately.

- `pure-untyped-container` flags uses of `serde_json::Value`, `serde_json::Map`, `toml::Value`, `serde_yaml::Value`, `serde_yml::Value` and `json!` in pure paths. The scanner follows imports in the same file, including grouped imports, chained aliases and in-file re-exports. Item type parameters shadow imported names. Put the exception on or above the use.
- `serde-bypass` flags a `Deserialize` derive, including an imported alias, when the type implements `TryFrom` in a scanned file of the same crate. In pure paths it also flags a derive when an inherent impl has `validate`, `compile`, `verify`, `check` or a public `new` returning `Result`. Use `#[serde(try_from = "WireType")]` to deserialize through a checked conversion. Put an exception on or above the type declaration. The scanner uses Cargo package boundaries and conventional Rust module paths to link files. With `--changed`, it uses all scanned production files to resolve constructors and reports findings in changed files.
