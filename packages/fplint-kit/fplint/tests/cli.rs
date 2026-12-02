use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Repo(PathBuf);
impl Repo {
    fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!("fplint-{label}-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn write(&self, path: &str, src: &str) {
        let file = self.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, src).unwrap();
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .current_dir(&self.0)
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@localhost",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_fplint"));
        cmd.current_dir(&self.0);
        cmd
    }

    fn run(&self, args: &[&str], status: i32) -> String {
        check(self.command().args(args).output().unwrap(), status)
    }
}

fn check(out: Output, status: i32) -> String {
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(status), "{text}");
    text
}

impl Drop for Repo {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn changed_tracks_modified_and_untracked_unicode_paths_only() {
    let repo = Repo::new("changed");
    repo.git(&["init", "-q"]);
    let tracked = "src/domain/вложенный путь/тест.rs";
    repo.write(tracked, "");
    let violation = "fn f() { println!(); }";
    repo.write("src/domain/unchanged.rs", violation);
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "fixture"]);
    repo.write(tracked, violation);
    let mut paths = vec![tracked.to_owned()];
    let mut n = 983u32;
    for _ in 0..12 {
        n = n.wrapping_mul(1664525).wrapping_add(1013904223);
        let path = format!("src/domain/雪 {n}/x\n{n}.rs");
        repo.write(&path, violation);
        paths.push(path);
    }
    let output = repo.run(&["--changed", "--no-clippy", "--limit", "0"], 1);
    for path in paths {
        assert!(output.contains(&format!("{path}:1 P6")), "{output}");
    }
    assert!(!output.contains("unchanged.rs"));
}

#[test]
fn missing_map_input_names_path_and_empty_source_succeeds() {
    let repo = Repo::new("map");
    repo.write("empty.rs", "// empty\n");
    assert!(repo.run(&["--map", "empty.rs"], 0).is_empty());
    let mut n = 7723u32;
    for _ in 0..12 {
        n = n.wrapping_mul(1664525).wrapping_add(1013904223);
        let missing = format!("нет {n}.rs");
        assert!(repo.run(&["--map", "empty.rs", &missing], 2).contains(&missing));
    }
}

#[test]
fn full_scan_fallback_reports_reason_and_checks_files() {
    let repo = Repo::new("base");
    repo.git(&["init", "-q"]);
    repo.write("src/domain/test.rs", "fn f() { println!(); }");
    let args = ["--no-clippy", "--changed", "--base", "missing-ref"];
    assert!(repo.run(&args, 2).contains("missing-ref"));
    let out = repo.run(&[&args[..], &["--allow-full-scan"]].concat(), 1);
    assert!(out.contains("missing-ref") && out.contains("full-scan fallback") && out.contains("pure-io"));
}

#[cfg(unix)]
#[test]
fn failed_clippy_with_warning_reports_linker_stderr() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::new("clippy");
    repo.write("cargo", r#"#!/bin/sh
echo '{"reason":"compiler-message","message":{"level":"warning","message":"unused","spans":[{"is_primary":true,"file_name":"src/x.rs","line_start":17}]}}'
echo 'fixture linker failure' >&2
exit 101
"#);
    fs::set_permissions(repo.0.join("cargo"), fs::Permissions::from_mode(0o700)).unwrap();
    let path = std::env::var_os("PATH").unwrap();
    let paths = std::iter::once(repo.0.clone()).chain(std::env::split_paths(&path));
    let out = check(
        repo.command()
            .env("PATH", std::env::join_paths(paths).unwrap())
            .output()
            .unwrap(),
        2,
    );
    assert!(out.contains("fixture linker failure") && out.contains("unused"));
    assert!(!out.contains("fplint: чисто"));
}

#[test]
fn failed_cargo_with_static_finding_reports_both_diagnostics() {
    let repo = Repo::new("cargo-static-finding");
    repo.write("src/domain/x.rs", "fn f() { println!(); }");
    let out = repo.run(&["src", "--", "--manifest-path", "missing/Cargo.toml"], 2);
    assert!(out.contains("pure-io"), "{out}");
    assert!(out.contains("cargo clippy failed") && out.contains("missing/Cargo.toml"), "{out}");
}

#[test]
fn external_cfg_test_module_is_excluded_from_lint_and_map() {
    let repo = Repo::new("ext-test-mod");
    repo.write("src/domain/x.rs", "pub fn ok() {}\n#[cfg(test)]\nmod tests;\n");
    repo.write("src/domain/x/tests.rs", "pub fn helper() { println!(); }\n");
    let lint_out = repo.run(&["--no-clippy"], 0);
    assert!(lint_out.contains("fplint: чисто"), "{lint_out}");
    let map_out = repo.run(&["--map"], 0);
    assert!(map_out.contains("pub fn ok()"), "{map_out}");
    assert!(!map_out.contains("helper"), "{map_out}");
}

#[test]
fn changed_does_not_leak_across_crates_with_matching_suffix() {
    let repo = Repo::new("changed-exact");
    repo.git(&["init", "-q"]);
    repo.write("src/domain/x.rs", "pub fn clean() {}\n");
    repo.write("crates/other/src/domain/x.rs", "pub fn dirty() { println!(); }\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "init"]);
    repo.write("src/domain/x.rs", "pub fn clean() -> u32 { 1 }\n");
    let out = repo.run(&["--changed", "--no-clippy"], 0);
    assert!(out.contains("fplint: чисто"), "{out}");
}

#[test]
fn changed_accepts_absolute_unicode_path() {
    let repo = Repo::new("changed-abs");
    repo.git(&["init", "-q"]);
    repo.write("src/domain/base.rs", "pub fn ok() {}\n");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "init"]);
    repo.write("src/domain/é.rs", "pub fn effect() { println!(); }\n");
    let abs = repo.0.join("src/domain/é.rs");
    let abs_str = abs.to_string_lossy().into_owned();
    let out = repo.run(&["--changed", "--no-clippy", &abs_str], 1);
    assert!(out.contains("pure-io"), "{out}");
}

#[test]
fn pure_domain_reports_both_p3_violations() {
    let repo = Repo::new("static-positive");
    repo.write(
        "src/domain/checked.rs",
        "use serde_json::Value;\ntype Dynamic = Value;\n#[derive(Deserialize)]\nstruct Checked(String);\nimpl Checked { fn verify(&self) {} }",
    );
    let out = repo.run(&["--no-clippy", "--pure", "domain"], 1);
    assert!(out.contains("src/domain/checked.rs:2 P3 pure-untyped-container"), "{out}");
    assert!(out.contains("src/domain/checked.rs:4 P3 serde-bypass"), "{out}");
}

#[test]
fn pure_core_clean_control_skips_dto_and_external_test_items() {
    let repo = Repo::new("static-negative");
    repo.write(
        "src/core/record.rs",
        "struct Value;\n#[derive(Deserialize)]\nstruct Dto(Value);\n#[cfg(test)] mod fixtures;",
    );
    repo.write(
        "src/core/record/fixtures.rs",
        "type T = serde_json::Value;\n#[derive(Deserialize)]\nstruct Checked;\nimpl Checked { fn verify(&self) {} }",
    );
    repo.write("src/other/version.rs", "type T = serde_json::Value;");
    let out = repo.run(&["--no-clippy", "--pure", "core"], 0);
    assert_eq!(out.trim(), "fplint: чисто");
}

#[cfg(unix)]
#[test]
fn clippy_config_found_near_forwarded_manifest() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::new("manifest-clippy-config");
    repo.write("tools/kit/clippy.toml", "");
    repo.write("tools/kit/fplint/Cargo.toml", "");
    repo.write("cargo", "#!/bin/sh\nexit 0\n");
    fs::set_permissions(repo.0.join("cargo"), fs::Permissions::from_mode(0o700)).unwrap();
    let path = std::env::var_os("PATH").unwrap();
    let paths = std::iter::once(repo.0.clone()).chain(std::env::split_paths(&path));
    let path = std::env::join_paths(paths).unwrap();
    for args in [
        vec!["--manifest-path", "tools/kit/fplint/Cargo.toml"],
        vec!["--manifest-path=tools/kit/fplint/Cargo.toml"],
    ] {
        let out = check(repo.command().env("PATH", &path).arg("--").args(args).output().unwrap(), 0);
        assert_eq!(out.trim(), "fplint: чисто");
    }
}

#[test]
fn scans_chained_imports_and_derives_with_generic_shadowing() {
    let repo = Repo::new("lexical");
    repo.write(
        "src/domain/lexical.rs",
        "use serde_json as sj; use sj::Value;\n\
         fn take(_: Value) {}\n\
         fn id<Value>(value: Value) -> Value { value }\n\
         use serde::Deserialize as De;\n\
         #[derive(De)]\n\
         struct Checked;\n\
         impl Checked { fn validate() {} }",
    );
    let output = repo.run(&["--no-clippy", "--pure", "domain", "src"], 1);
    assert!(
        output.contains("lexical.rs:2 P3 pure-untyped-container"),
        "{output}"
    );
    assert!(output.contains("lexical.rs:6 P3 serde-bypass"), "{output}");
    assert_eq!(output.matches(" P3 ").count(), 2, "{output}");
}

#[test]
fn finds_sibling_constructors_with_crate_and_module_isolation() {
    let repo = Repo::new("sibling");
    for package in ["domain-crate", "other-crate"] {
        repo.write(
            &format!("{package}/Cargo.toml"),
            &format!("[package]\nname = \"{package}\"\nversion = \"0.0.0\"\nedition = \"2021\""),
        );
        repo.write(&format!("{package}/src/lib.rs"), "mod domain;");
    }
    repo.write(
        "domain-crate/src/domain/mod.rs",
        "mod a; mod b; mod unrelated;",
    );
    repo.write("other-crate/src/domain/mod.rs", "mod a;");
    let declarations =
        "#[derive(Deserialize)]\npub struct Pos(u32);\n#[derive(Deserialize)]\npub struct Other(u32);";
    repo.write("domain-crate/src/domain/a.rs", declarations);
    repo.write("other-crate/src/domain/a.rs", declarations);
    repo.write("domain-crate/src/domain/unrelated.rs", declarations);
    repo.write(
        "domain-crate/src/domain/b.rs",
        "use super::a::Pos as Positive; use crate::domain::a as types;\n\
         impl Positive { pub fn new(v: u32) -> Result<Self, E> { make(v) } }\n\
         impl TryFrom<u32> for types::Other {}\n\
         struct NoDerive; impl TryFrom<u32> for NoDerive {}",
    );
    let output = repo.run(
        &[
            "--no-clippy",
            "--pure",
            "domain",
            "domain-crate",
            "other-crate",
        ],
        1,
    );
    assert!(
        output.contains("domain-crate/src/domain/a.rs:2 P3 serde-bypass"),
        "{output}"
    );
    assert!(
        output.contains("domain-crate/src/domain/a.rs:4 P3 serde-bypass"),
        "{output}"
    );
    assert_eq!(output.matches(" P3 ").count(), 2, "{output}");
}

#[test]
fn changed_binary_declaration_uses_unchanged_sibling_impl() {
    let repo = Repo::new("binary-context");
    repo.git(&["init", "-q"]);
    repo.write("Cargo.toml", "[package]\nname = \"fixture\"\nversion = \"0.0.0\"");
    repo.write("src/lib.rs", "#[derive(Deserialize)]\nstruct Pos;");
    repo.write("src/main.rs", "mod checks;\nfn main() {}\nstruct Pos;");
    repo.write("src/checks.rs", "use super::Pos; impl TryFrom<u32> for Pos {}");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "fixture"]);
    repo.write("src/main.rs", "mod checks;\nfn main() {}\n#[derive(Deserialize)]\nstruct Pos;");
    let out = repo.run(&["--no-clippy", "--changed", "--base", "HEAD", "src"], 1);
    assert!(out.contains("src/main.rs:4 P3 serde-bypass"), "{out}");
    let out = repo.run(&["--no-clippy", "src"], 1);
    assert_eq!(out.matches(" P3 ").count(), 1, "{out}");
}

#[test]
fn workspace_keep_going_denied_lint_plus_build_script_failure_exits_2() {
    let repo = Repo::new("ws-keep-going-build-fail");
    repo.write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"lint-fail\", \"build-fail\"]\nresolver = \"2\"\n",
    );
    repo.write(
        "lint-fail/Cargo.toml",
        "[package]\nname = \"lint-fail\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    repo.write(
        "lint-fail/src/lib.rs",
        "#![deny(clippy::todo)]\npub fn f() { todo!(); }\n",
    );
    repo.write(
        "build-fail/Cargo.toml",
        "[package]\nname = \"build-fail\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    repo.write(
        "build-fail/build.rs",
        "fn main() { eprintln!(\"FPLINT_QA2_BUILD_SENTINEL\"); std::process::exit(1); }\n",
    );
    repo.write("build-fail/src/lib.rs", "pub fn ok() -> u32 { 1 }\n");
    let out = repo.run(
        &[
            "lint-fail/src",
            "--",
            "--manifest-path",
            "Cargo.toml",
            "--workspace",
            "--keep-going",
        ],
        2,
    );
    assert!(out.contains("lint-fail/src/lib.rs:2 P1 todo"), "{out}");
    assert!(out.contains("FPLINT_QA2_BUILD_SENTINEL"), "{out}");
}
