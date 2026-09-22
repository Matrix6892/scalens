//! Bounded source-and-experience preparation for one pilot dispatch decision.
//!
//! [`prepare_pilot`] reads one closed request, returns the exact bytes of the
//! sources the caller declared, their digests, and the experience the existing
//! compiler produced for the declared delivery. It calls no provider, opens no
//! network, reserves no capacity and selects no route, so `dispatch_allowed` is
//! always `false`: this validates supplied context and nothing else. A matching
//! digest proves that the returned text is the file that was declared, never
//! that the declared set of sources is semantically complete.
//!
//! Every refusal starts with one frozen class plus a colon. The remainder is a
//! human detail and is not part of the contract.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::brief::digest;
use crate::learning::LearningCycle;

/// The request shape, the path shapes and everything else decided before a file
/// is opened.
const INVALID_REQUEST: &str = "invalid_request";
/// A declared source is not present under the canonical repository root.
const SOURCE_MISSING: &str = "source_missing";
/// The bytes that were read do not hash to the declared digest.
const SOURCE_DIGEST_MISMATCH: &str = "source_digest_mismatch";
/// A symlink, a non-regular file, an encoding or a size bound.
const SOURCE_UNREADABLE: &str = "source_unreadable";
/// The existing experience compiler refused the declared delivery.
const EXPERIENCE_REFUSED: &str = "experience_refused";

const SCHEMA_VERSION: i64 = 1;
const PREPARATION_KIND: &str = "pilot_dispatch_preparation";
/// Only catalog schema 2 carries `required_cards`, so only schema 2 can make
/// the experience mandatory. The catalog itself stays the existing parser's.
const CATALOG_VERSION: i64 = 2;
const MIN_SOURCES: usize = 1;
const MAX_SOURCES: usize = 16;
const MAX_SOURCE_BYTES: u64 = 512 * 1024;
const MAX_TOTAL_BYTES: u64 = 2 * 1024 * 1024;
const SHA256_HEX: usize = 64;
const SOURCE_ID_PREFIX: &str = "src-";
const MIN_SOURCE_ID_TAIL: usize = 3;
const MAX_SOURCE_ID_TAIL: usize = 64;
const CONTRACT_ROLE: &str = "contract";
const ROLES: [&str; 3] = [CONTRACT_ROLE, "helper", "doc"];

/// Prepares bounded context for a later dispatch decision, and never admission.
pub fn prepare_pilot(request: &Value) -> Result<Value, String> {
    let prepared = read_request(request)?;
    let (sources, manifest) = read_sources(&prepared.repo_root, &prepared.declared)?;
    // The existing compiler owns the catalog, the cards and the refusal when a
    // declared card is not delivered. Its result travels back unchanged, and no
    // experience state is created or altered on either path.
    let experience = LearningCycle::new(&prepared.store_root)
        .prepare_experience(&prepared.experience_request, &prepared.catalog)
        .map_err(|error| refuse(EXPERIENCE_REFUSED, error))?;
    Ok(json!({
        "schema_version": SCHEMA_VERSION,
        "preparation_kind": PREPARATION_KIND,
        "advisory": true,
        "policy_effect": "none",
        "dispatch_allowed": false,
        "repo_root": path_text(&prepared.repo_root)?,
        "state_root": prepared.state_root,
        "request_digest": request_digest(request)?,
        "manifest_digest": request_digest(&Value::Array(manifest))?,
        "sources": sources,
        "experience": experience,
    }))
}

fn refuse(class: &str, detail: impl std::fmt::Display) -> String {
    format!("{class}: {detail}")
}

fn invalid(detail: impl std::fmt::Display) -> String {
    refuse(INVALID_REQUEST, detail)
}

fn unreadable(detail: impl std::fmt::Display) -> String {
    refuse(SOURCE_UNREADABLE, detail)
}

/// A `serde_json::Value` always encodes, so this only forwards the impossible.
fn request_digest(value: &Value) -> Result<String, String> {
    digest(value).map_err(invalid)
}

fn path_text(path: &Path) -> Result<String, String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid(format!("{} is not valid UTF-8", path.display())))
}

/// One declared source, before anything has been read from disk.
struct Declared {
    source_id: String,
    path: String,
    role: String,
    sha256: String,
}

/// The accepted request. `state_root` is the supplied absolute path, echoed to
/// the caller unchanged; `store_root` is the canonical path the existing store
/// is opened at, so an OS canonical alias such as macOS `/var` still resolves
/// to the caller's own state.
struct Prepared {
    repo_root: PathBuf,
    state_root: String,
    store_root: PathBuf,
    declared: Vec<Declared>,
    experience_request: Value,
    catalog: Value,
}

/// Reads exactly the declared fields of one object and refuses the rest.
struct Closed {
    path: String,
    map: Map<String, Value>,
}

impl Closed {
    fn new(value: &Value, path: &str) -> Result<Self, String> {
        let map = value
            .as_object()
            .ok_or_else(|| invalid(format!("{path} must be a JSON object")))?;
        Ok(Self {
            path: path.to_owned(),
            map: map.clone(),
        })
    }

    fn take(&mut self, name: &str) -> Result<Value, String> {
        self.map
            .remove(name)
            .ok_or_else(|| invalid(format!("{}.{name} is required", self.path)))
    }

    fn text(&mut self, name: &str) -> Result<String, String> {
        let value = self.take(name)?;
        value
            .as_str()
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| invalid(format!("{}.{name} must be a non-empty string", self.path)))
    }

    fn finish(self) -> Result<(), String> {
        match self.map.keys().next() {
            Some(name) => Err(invalid(format!(
                "{}.{name} is not a known field",
                self.path
            ))),
            None => Ok(()),
        }
    }
}

/// Decides the whole outer structure, both roots and the catalog version before
/// any file is opened, so a malformed request never reaches the filesystem or
/// the experience store.
fn read_request(request: &Value) -> Result<Prepared, String> {
    let mut reader = Closed::new(request, "request")?;
    if reader.take("schema_version")?.as_i64() != Some(SCHEMA_VERSION) {
        return Err(invalid(format!(
            "request.schema_version must be {SCHEMA_VERSION}"
        )));
    }
    let repo_root = reader.text("repo_root")?;
    let state_root = reader.text("state_root")?;
    let sources = reader.take("sources")?;
    let experience = reader.take("experience")?;
    reader.finish()?;

    let repo_root = canonical_directory(&repo_root)?;
    let store_root = store_root(&state_root)?;
    let (experience_request, catalog) = read_experience(&experience)?;
    let declared = read_declared(&sources)?;
    Ok(Prepared {
        repo_root,
        state_root,
        store_root,
        declared,
        experience_request,
        catalog,
    })
}

/// A root is supplied absolute and without parent traversal. There is no
/// working-directory fallback, so the same request yields the same answer from
/// anywhere. An OS canonical alias is resolved, not refused.
fn check_root(raw: &str, name: &str) -> Result<(), String> {
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err(invalid(format!("{name} must be an absolute path")));
    }
    if path.components().any(|part| part == Component::ParentDir) {
        return Err(invalid(format!("{name} must not traverse a parent")));
    }
    Ok(())
}

fn canonical_directory(raw: &str) -> Result<PathBuf, String> {
    check_root(raw, "request.repo_root")?;
    let canonical = Path::new(raw)
        .canonicalize()
        .map_err(|cause| invalid(format!("request.repo_root must canonicalize: {cause}")))?;
    if !canonical.is_dir() {
        return Err(invalid("request.repo_root must be an existing directory"));
    }
    Ok(canonical)
}

/// The state root may be absent; the existing compiler then finds no evidence
/// and refuses the declared delivery without creating anything.
fn store_root(raw: &str) -> Result<PathBuf, String> {
    check_root(raw, "request.state_root")?;
    let supplied = PathBuf::from(raw);
    match supplied.symlink_metadata() {
        Ok(_) => supplied
            .canonicalize()
            .map_err(|cause| invalid(format!("request.state_root must canonicalize: {cause}"))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(supplied),
        Err(cause) => Err(invalid(format!(
            "request.state_root is not inspectable: {cause}"
        ))),
    }
}

/// The experience pair is closed here; its contents belong to the existing
/// preparation request and catalog parsers, which are not duplicated.
fn read_experience(value: &Value) -> Result<(Value, Value), String> {
    let mut reader = Closed::new(value, "request.experience")?;
    let request = reader.take("request")?;
    let catalog = reader.take("catalog")?;
    reader.finish()?;
    if catalog["schema_version"].as_i64() != Some(CATALOG_VERSION) {
        return Err(invalid(format!(
            "request.experience.catalog.schema_version must be {CATALOG_VERSION}"
        )));
    }
    Ok((request, catalog))
}

fn read_declared(value: &Value) -> Result<Vec<Declared>, String> {
    let entries = value
        .as_array()
        .ok_or_else(|| invalid("request.sources must be an array"))?;
    if !(MIN_SOURCES..=MAX_SOURCES).contains(&entries.len()) {
        return Err(invalid(format!(
            "request.sources must hold {MIN_SOURCES}..={MAX_SOURCES} entries, found {}",
            entries.len()
        )));
    }
    let mut declared: Vec<Declared> = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        let at = format!("request.sources[{index}]");
        let mut reader = Closed::new(entry, &at)?;
        let source_id = reader.text("source_id")?;
        let path = reader.text("path")?;
        let role = reader.text("role")?;
        let sha256 = reader.text("sha256")?;
        reader.finish()?;
        check_source_id(&source_id, &at)?;
        check_relative_path(&path, &at)?;
        if !ROLES.contains(&role.as_str()) {
            return Err(invalid(format!("{at}.role must be {}", ROLES.join(", "))));
        }
        check_sha256(&sha256, &at)?;
        if declared.iter().any(|other| other.source_id == source_id) {
            return Err(invalid(format!("{at}.source_id repeats an earlier source")));
        }
        if declared.iter().any(|other| other.path == path) {
            return Err(invalid(format!("{at}.path repeats an earlier source")));
        }
        declared.push(Declared {
            source_id,
            path,
            role,
            sha256,
        });
    }
    // A helper is optional when there is no dependency, but the caller is
    // responsible for declaring the helpers it does depend on.
    if !declared.iter().any(|source| source.role == CONTRACT_ROLE) {
        return Err(invalid("request.sources must declare one contract source"));
    }
    Ok(declared)
}

/// `src-` plus 3..=64 lowercase letters, digits or dashes.
fn check_source_id(id: &str, at: &str) -> Result<(), String> {
    let tail = id.strip_prefix(SOURCE_ID_PREFIX).unwrap_or_default();
    let shaped = (MIN_SOURCE_ID_TAIL..=MAX_SOURCE_ID_TAIL).contains(&tail.len())
        && tail
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if !shaped {
        return Err(invalid(format!(
            "{at}.source_id must match src-[a-z0-9-]{{3,64}}"
        )));
    }
    Ok(())
}

/// A relative POSIX path of normal components only: the empty component covers
/// a leading slash and a doubled separator, and the dot components cover both
/// forms of traversal.
fn check_relative_path(path: &str, at: &str) -> Result<(), String> {
    let refused = |detail: &str| Err(invalid(format!("{at}.path {detail}")));
    if path.contains('\\') || path.contains('\0') {
        return refused("must not contain a backslash or a NUL byte");
    }
    if path.is_empty() || path.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return refused("must be a relative POSIX path of normal components");
    }
    Ok(())
}

fn check_sha256(value: &str, at: &str) -> Result<(), String> {
    let hex = value.len() == SHA256_HEX
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !hex {
        return Err(invalid(format!(
            "{at}.sha256 must be a lowercase hex SHA-256 digest"
        )));
    }
    Ok(())
}

/// Reads every declared source once. The digest and the returned text describe
/// exactly the bytes that were read, and the aggregate bound is decided on
/// those same bytes rather than on metadata.
fn read_sources(
    repo_root: &Path,
    declared: &[Declared],
) -> Result<(Vec<Value>, Vec<Value>), String> {
    let mut sources = Vec::with_capacity(declared.len());
    let mut manifest = Vec::with_capacity(declared.len());
    let mut total: u64 = 0;
    for source in declared {
        let path = resolve(repo_root, &source.path)?;
        let bytes = read_bounded(&path, &source.path)?;
        let size = bytes.len() as u64;
        total += size;
        if total > MAX_TOTAL_BYTES {
            return Err(unreadable(format!(
                "declared sources exceed {MAX_TOTAL_BYTES} aggregate bytes"
            )));
        }
        let sha256 = super::sha256(&bytes);
        // Readability is decided before identity: bytes that are not source
        // text at all are unreadable whether or not they still hash to the
        // declared digest, and only a readable source can mismatch it.
        let text = String::from_utf8(bytes)
            .map_err(|_| unreadable(format!("{} is not valid UTF-8", source.path)))?;
        if sha256 != source.sha256 {
            return Err(refuse(
                SOURCE_DIGEST_MISMATCH,
                format!("{} does not hash to its declared digest", source.path),
            ));
        }
        manifest.push(json!({
            "source_id": source.source_id,
            "path": source.path,
            "role": source.role,
            "sha256": sha256,
            "bytes": size,
        }));
        sources.push(json!({
            "source_id": source.source_id,
            "path": source.path,
            "role": source.role,
            "sha256": sha256,
            "bytes": size,
            "text": text,
        }));
    }
    Ok((sources, manifest))
}

/// Walks the declared path below the canonical repository root and refuses a
/// symlink in any component, so no declared source resolves outside the root.
fn resolve(repo_root: &Path, relative: &str) -> Result<PathBuf, String> {
    let mut path = repo_root.to_path_buf();
    for component in relative.split('/') {
        path.push(component);
        let metadata = fs::symlink_metadata(&path).map_err(|cause| match cause.kind() {
            ErrorKind::NotFound => refuse(
                SOURCE_MISSING,
                format!("{relative} is not present under the repository root"),
            ),
            _ => unreadable(format!("{relative} is not inspectable: {cause}")),
        })?;
        if metadata.file_type().is_symlink() {
            return Err(unreadable(format!(
                "{relative} resolves through a symlink at {}",
                path.display()
            )));
        }
    }
    Ok(path)
}

/// Reads at most one byte more than the per-file bound from a regular file, so
/// a file that grows after its metadata was read is still refused for size.
/// Every refusal names the source as the caller declared it.
fn read_bounded(path: &Path, declared: &str) -> Result<Vec<u8>, String> {
    let file = OpenOptions::new()
        .read(true)
        // Open without waiting on a FIFO/device, then reject nonregular files.
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|cause| match cause.kind() {
            ErrorKind::NotFound => refuse(SOURCE_MISSING, format!("{declared} is not present")),
            _ => unreadable(format!("cannot open {declared}: {cause}")),
        })?;
    let metadata = file
        .metadata()
        .map_err(|cause| unreadable(format!("cannot inspect {declared}: {cause}")))?;
    if !metadata.is_file() {
        return Err(unreadable(format!("{declared} is not a regular file")));
    }
    let mut bytes = Vec::new();
    file.take(MAX_SOURCE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|cause| unreadable(format!("cannot read {declared}: {cause}")))?;
    if bytes.len() as u64 > MAX_SOURCE_BYTES {
        return Err(unreadable(format!(
            "{declared} exceeds {MAX_SOURCE_BYTES} bytes"
        )));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brief::sha256_bytes;
    use std::os::unix::fs::symlink;

    const CONTRACT_TEXT: &str = "pub fn prepare() -> bool { false }\n";
    const HELPER_TEXT: &str = "// helper the contract depends on\n";

    /// One recorded observation the advisory card names as its evidence.
    fn event() -> Value {
        let actor = json!({"role":"implement","manufacturer":"test","provider":"test",
            "model_requested":"test","model_observed":"unknown","effort_requested":"high",
            "effort_observed":"unknown","harness":"test","harness_version":"1"});
        json!({"schema_version":1,"experience_id":"incident-access",
            "recorded_at":"2026-09-20T16:00:00Z","project":"scalens",
            "task_family":"runtime-preflight","task_contract_digest":"a".repeat(64),
            "brief_digest":"b".repeat(64),
            "direction":{"setters":[actor.clone()],"executor":actor,"reviewers":[]},
            "prior_experience_id":null,"intervention":"Fixture","prediction":null,
            "outcome":{"status":"failed","cause":"environment","summary":"Missing source access"},
            "cost":{"reported_usd":null,"estimated_usd":null,"wall_ms":null,"root_review_ms":null},
            "evidence_refs":["test:fixture"],"tags":["fixture"]})
    }

    fn card() -> Value {
        json!({"card_id":"card-access","card_version":1,"project":"scalens",
            "task_family":"backlog-execution","scope":"transferable_hypothesis",
            "direction_source_experience_id":null,"when":"Новое задание",
            "instruction":"Если доступ закрыт, то передай текст источника.",
            "failure_prevented":"Повтор отказа доступа","evidence_ids":["incident-access"],
            "evidence_strength":"not_tested_hypothesis","uncertainty":"гипотеза: другой исполнитель",
            "tags":["advisory-capsule","fixture"]})
    }

    fn experience_request() -> Value {
        json!({"schema_version":1,
            "target":{"project":"scalens","task_family":"backlog-execution","direction":null},
            "byte_budget":2048})
    }

    /// Only a schema 2 catalog declares a delivery, so only it can be refused
    /// for a card the compiler did not select.
    fn catalog() -> Value {
        json!({"schema_version":2,"candidates":[card()],
            "required_cards":[{"card_id":"card-access","card_version":1}]})
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        repo: PathBuf,
        state: PathBuf,
    }

    impl Fixture {
        /// A repository with one contract and one helper source, and a state
        /// root seeded with the evidence the required card names.
        fn new() -> Self {
            let fixture = Self::bare();
            LearningCycle::new(&fixture.state)
                .record_experience(&event())
                .unwrap();
            fixture
        }

        /// The same repository, with a state root that does not exist yet.
        fn bare() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let canonical = dir.path().canonicalize().unwrap();
            let repo = canonical.join("repo");
            fs::create_dir_all(repo.join("src")).unwrap();
            fs::write(repo.join("src/contract.rs"), CONTRACT_TEXT).unwrap();
            fs::write(repo.join("src/helper.rs"), HELPER_TEXT).unwrap();
            let state = canonical.join("state");
            Self {
                _dir: dir,
                repo,
                state,
            }
        }

        fn request(&self) -> Value {
            json!({
                "schema_version": 1,
                "repo_root": self.repo.to_str().unwrap(),
                "state_root": self.state.to_str().unwrap(),
                "sources": [
                    {"source_id":"src-contract","path":"src/contract.rs","role":"contract",
                     "sha256": sha256_bytes(CONTRACT_TEXT.as_bytes())},
                    {"source_id":"src-helper","path":"src/helper.rs","role":"helper",
                     "sha256": sha256_bytes(HELPER_TEXT.as_bytes())},
                ],
                "experience": {"request": experience_request(), "catalog": catalog()},
            })
        }
    }

    fn class_of(error: &str) -> &str {
        error.split_once(": ").expect("class and detail").0
    }

    fn expect_class(request: &Value, class: &str, case: &str) {
        let error = prepare_pilot(request).expect_err(case);
        assert_eq!(class_of(&error), class, "{case}: {error}");
    }

    #[test]
    fn valid_request_returns_the_frozen_schema_without_granting_admission() {
        let fixture = Fixture::new();
        let request = fixture.request();
        let result = prepare_pilot(&request).unwrap();

        assert_eq!(
            result.as_object().unwrap().keys().collect::<Vec<_>>(),
            vec![
                "advisory",
                "dispatch_allowed",
                "experience",
                "manifest_digest",
                "policy_effect",
                "preparation_kind",
                "repo_root",
                "request_digest",
                "schema_version",
                "sources",
                "state_root",
            ]
        );
        assert_eq!(result["schema_version"], json!(1));
        assert_eq!(result["preparation_kind"], "pilot_dispatch_preparation");
        assert_eq!(result["advisory"], json!(true));
        assert_eq!(result["policy_effect"], "none");
        // Validated context is not a permission: nothing here attests a
        // credential, a quota or a capability, and nothing reserves capacity.
        assert_eq!(result["dispatch_allowed"], json!(false));

        assert_eq!(
            result["repo_root"],
            json!(fixture.repo.canonicalize().unwrap().to_str().unwrap())
        );
        assert_eq!(result["state_root"], json!(fixture.state.to_str().unwrap()));
        assert_eq!(
            result["sources"],
            json!([
                {"source_id":"src-contract","path":"src/contract.rs","role":"contract",
                 "sha256": sha256_bytes(CONTRACT_TEXT.as_bytes()),
                 "bytes": CONTRACT_TEXT.len(), "text": CONTRACT_TEXT},
                {"source_id":"src-helper","path":"src/helper.rs","role":"helper",
                 "sha256": sha256_bytes(HELPER_TEXT.as_bytes()),
                 "bytes": HELPER_TEXT.len(), "text": HELPER_TEXT},
            ])
        );
        assert_eq!(result["request_digest"], json!(digest(&request).unwrap()));
        // The manifest binds identity, role, digest and size in input order,
        // independently of how the implementation assembles them.
        let manifest = json!([
            {"source_id":"src-contract","path":"src/contract.rs","role":"contract",
             "sha256": sha256_bytes(CONTRACT_TEXT.as_bytes()), "bytes": CONTRACT_TEXT.len()},
            {"source_id":"src-helper","path":"src/helper.rs","role":"helper",
             "sha256": sha256_bytes(HELPER_TEXT.as_bytes()), "bytes": HELPER_TEXT.len()},
        ]);
        assert_eq!(result["manifest_digest"], json!(digest(&manifest).unwrap()));

        // The next consumer of the experience field is whoever reads the
        // advice, so it must be the compiler's own result, unchanged.
        let direct = LearningCycle::new(&fixture.state)
            .prepare_experience(&experience_request(), &catalog())
            .unwrap();
        assert_eq!(result["experience"], direct);
        assert_eq!(
            result["experience"]["preparation_kind"],
            "required_experience_preparation"
        );
        assert!(
            result["experience"]["brief_text"]
                .as_str()
                .unwrap()
                .contains("Если доступ закрыт")
        );
        assert_eq!(result, prepare_pilot(&request).unwrap());
    }

    #[test]
    fn a_declared_helper_that_is_absent_is_source_missing() {
        let fixture = Fixture::new();
        fs::remove_file(fixture.repo.join("src/helper.rs")).unwrap();
        expect_class(&fixture.request(), SOURCE_MISSING, "absent helper");

        let mut request = fixture.request();
        request["sources"][1]["path"] = json!("src/absent/helper.rs");
        expect_class(&request, SOURCE_MISSING, "absent directory component");
    }

    #[test]
    fn bytes_that_changed_since_they_were_declared_are_a_digest_mismatch() {
        let fixture = Fixture::new();
        fs::write(
            fixture.repo.join("src/helper.rs"),
            "// edited after declaration\n",
        )
        .unwrap();
        expect_class(&fixture.request(), SOURCE_DIGEST_MISMATCH, "changed bytes");
    }

    #[test]
    fn symlinks_non_regular_oversize_and_non_utf8_sources_are_unreadable() {
        let fixture = Fixture::new();
        let oversize = vec![b'x'; 512 * 1024 + 1];
        let binary = [0xffu8, 0xfe];

        symlink("contract.rs", fixture.repo.join("src/linked.rs")).unwrap();
        symlink("src", fixture.repo.join("alias")).unwrap();
        fs::write(fixture.repo.join("src/oversize.rs"), &oversize).unwrap();
        fs::write(fixture.repo.join("src/binary.rs"), binary).unwrap();

        for (path, sha256, case) in [
            (
                "src/linked.rs",
                sha256_bytes(CONTRACT_TEXT.as_bytes()),
                "final component is a symlink",
            ),
            (
                "alias/contract.rs",
                sha256_bytes(CONTRACT_TEXT.as_bytes()),
                "intermediate component is a symlink",
            ),
            (
                "src",
                sha256_bytes(CONTRACT_TEXT.as_bytes()),
                "declared source is a directory",
            ),
            (
                "src/oversize.rs",
                sha256_bytes(&oversize),
                "file exceeds the per-file bound",
            ),
            (
                "src/binary.rs",
                sha256_bytes(&binary),
                "file is not valid UTF-8",
            ),
            (
                "src/binary.rs",
                sha256_bytes(CONTRACT_TEXT.as_bytes()),
                "unreadable bytes are not reported as a digest mismatch",
            ),
        ] {
            let mut request = fixture.request();
            request["sources"][1] = json!({"source_id":"src-case","path":path,
                "role":"doc","sha256":sha256});
            expect_class(&request, SOURCE_UNREADABLE, case);
        }
    }

    #[test]
    fn the_aggregate_bound_is_decided_on_the_bytes_that_were_read() {
        let fixture = Fixture::new();
        let block = vec![b'x'; 512 * 1024];
        let declared = sha256_bytes(&block);
        let mut sources = Vec::new();
        for index in 0..4 {
            let path = format!("src/block-{index}.rs");
            fs::write(fixture.repo.join(&path), &block).unwrap();
            sources.push(
                json!({"source_id": format!("src-block-{index}"), "path": path,
                "role": "doc", "sha256": declared}),
            );
        }
        let mut request = fixture.request();
        // Every block is exactly the per-file bound, so only the aggregate of
        // the bytes that were actually read can refuse the fourth one.
        request["sources"] = json!([request["sources"][0].clone()]);
        for source in &sources[..3] {
            request["sources"]
                .as_array_mut()
                .unwrap()
                .push(source.clone());
        }
        assert!(prepare_pilot(&request).is_ok(), "three blocks fit");
        request["sources"]
            .as_array_mut()
            .unwrap()
            .push(sources[3].clone());
        expect_class(&request, SOURCE_UNREADABLE, "aggregate bound");
    }

    #[test]
    fn malformed_requests_refuse_before_any_source_or_state_is_touched() {
        let fixture = Fixture::bare();
        let valid = fixture.request();
        let relative_repo = fixture
            .repo
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        // A traversal that would resolve to the real root if it were only
        // canonicalized, so a lexical check is the only thing that catches it.
        let traversing_repo = format!("{}/../repo", fixture.repo.to_str().unwrap());

        let mut cases: Vec<(&str, Value)> = Vec::new();
        let mut push = |case: &'static str, mutate: &dyn Fn(&mut Value)| {
            let mut request = valid.clone();
            mutate(&mut request);
            cases.push((case, request));
        };
        push("relative repo_root", &|request| {
            request["repo_root"] = json!(relative_repo)
        });
        push("traversing repo_root", &|request| {
            request["repo_root"] = json!(traversing_repo)
        });
        push("relative state_root", &|request| {
            request["state_root"] = json!("state")
        });
        push("traversing state_root", &|request| {
            request["state_root"] = json!("/tmp/../state")
        });
        push("wrong schema version", &|request| {
            request["schema_version"] = json!(2)
        });
        push("unknown top field", &|request| {
            request["dispatch_allowed"] = json!(true)
        });
        push("unknown source field", &|request| {
            request["sources"][0]["cache"] = json!(true)
        });
        push("unknown experience field", &|request| {
            request["experience"]["state"] = json!(true)
        });
        push("catalog schema 1", &|request| {
            request["experience"]["catalog"] = json!({"schema_version":1,"candidates":[card()]})
        });
        push("traversing source path", &|request| {
            request["sources"][1]["path"] = json!("../outside.rs")
        });
        push("absolute source path", &|request| {
            request["sources"][1]["path"] = json!("/etc/hosts")
        });
        push("backslash source path", &|request| {
            request["sources"][1]["path"] = json!("src\\helper.rs")
        });
        push("duplicate source id", &|request| {
            request["sources"][1]["source_id"] = json!("src-contract")
        });
        push("duplicate path", &|request| {
            request["sources"][1]["path"] = json!("src/contract.rs")
        });
        push("malformed source id", &|request| {
            request["sources"][1]["source_id"] = json!("helper")
        });
        push("unknown role", &|request| {
            request["sources"][1]["role"] = json!("fixture")
        });
        push("no contract source", &|request| {
            request["sources"][0]["role"] = json!("doc")
        });
        push("uppercase digest", &|request| {
            request["sources"][1]["sha256"] =
                json!(sha256_bytes(HELPER_TEXT.as_bytes()).to_uppercase())
        });
        push("empty source list", &|request| {
            request["sources"] = json!([])
        });

        for (case, request) in cases {
            expect_class(&request, INVALID_REQUEST, case);
            assert!(!fixture.state.exists(), "{case} created the state root");
        }
    }

    #[test]
    fn a_required_card_without_its_evidence_refuses_and_creates_no_state() {
        let absent = Fixture::bare();
        expect_class(&absent.request(), EXPERIENCE_REFUSED, "absent state root");
        assert!(!absent.state.exists(), "the state root was created");

        let empty = Fixture::bare();
        fs::create_dir_all(&empty.state).unwrap();
        expect_class(&empty.request(), EXPERIENCE_REFUSED, "empty state root");
        assert_eq!(
            fs::read_dir(&empty.state).unwrap().count(),
            0,
            "an existing empty state root gained a file"
        );
    }

    #[test]
    fn roots_supplied_through_an_os_canonical_alias_still_resolve() {
        let fixture = Fixture::new();
        let alias = fixture.repo.parent().unwrap().join("alias");
        symlink(fixture.repo.parent().unwrap(), &alias).unwrap();
        let mut request = fixture.request();
        request["repo_root"] = json!(alias.join("repo").to_str().unwrap());
        request["state_root"] = json!(alias.join("state").to_str().unwrap());

        let result = prepare_pilot(&request).unwrap();
        assert_eq!(
            result["repo_root"],
            json!(fixture.repo.canonicalize().unwrap().to_str().unwrap())
        );
        // The echoed state root stays exactly what the caller supplied.
        assert_eq!(
            result["state_root"],
            json!(alias.join("state").to_str().unwrap())
        );
        assert_eq!(
            result["sources"],
            prepare_pilot(&fixture.request()).unwrap()["sources"]
        );
    }
}
