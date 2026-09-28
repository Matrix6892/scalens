//! Pinned Claude Code binary lookup.
//!
//! A prepared job seals the Claude Code release observed when it was prepared
//! and the SHA-256 of that binary. Claude Code auto-updates, so the default
//! `claude` entry point can move to a newer release in the middle of a cycle.
//! Old releases stay installed as version-named files under
//! `~/.local/share/claude/versions/`, so the bridge first re-finds the
//! immutable sealed release file instead of trusting the mutable entry point;
//! only when it is gone does the observed entry point decide, and a different
//! release there is refused as `harness_changed_since_prepare`. This module
//! provides that lookup as a pure, side-effect-free function.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Streaming hash buffer size used while reading the candidate binary.
const HASH_BUFFER_BYTES: usize = 64 * 1024;

/// Number of lowercase hex characters in a SHA-256 digest.
const EXPECTED_HASH_LEN: usize = 64;

/// Failure modes of [`pinned_claude_binary`].
#[derive(Debug, PartialEq, Eq)]
pub enum PinError {
    /// release is not a path-safe version accepted by the Claude harness
    InvalidRelease(String),
    /// expected hash is not 64 lowercase hex characters
    InvalidExpectedHash(String),
    /// the versions entry exists but is a symlink, directory or other non-regular file
    NotRegularFile(PathBuf),
    /// the file exists but its SHA-256 differs
    HashMismatch {
        path: PathBuf,
        expected: String,
        actual: String,
    },
    /// reading the file failed (message of the io error)
    Unreadable { path: PathBuf, message: String },
}

/// Find the pinned Claude Code binary for `release` under `versions_dir`.
///
/// The lookup is metadata- and byte-based only: it never follows symlinks (a
/// symlink entry is rejected even when its target is the correct regular file)
/// and it never executes the candidate. It returns `Ok(None)` when
/// `versions_dir/<release>` does not exist, and `Ok(Some(path))` only when the
/// entry is a regular file whose lowercase-hex SHA-256 equals
/// `expected_sha256`. An optional `sha256:` prefix on `expected_sha256` is
/// stripped before validation and comparison.
pub fn pinned_claude_binary(
    versions_dir: &Path,
    release: &str,
    expected_sha256: &str,
) -> Result<Option<PathBuf>, PinError> {
    if !is_valid_release(release) {
        return Err(PinError::InvalidRelease(release.to_owned()));
    }

    let expected = normalize_expected_hash(expected_sha256)
        .ok_or_else(|| PinError::InvalidExpectedHash(expected_sha256.to_owned()))?;

    let path = versions_dir.join(release);

    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(PinError::Unreadable {
                path,
                message: error.to_string(),
            });
        }
    };

    // `symlink_metadata` does not follow the link, so a symlink reports its
    // link type here and is rejected alongside directories and other special
    // entries.
    if !metadata.file_type().is_file() {
        return Err(PinError::NotRegularFile(path));
    }

    let actual = hash_file(&path)?;

    if actual == expected {
        Ok(Some(path))
    } else {
        Err(PinError::HashMismatch {
            path,
            expected,
            actual,
        })
    }
}

/// Match the Claude harness release grammar, including its path-safe suffix.
fn is_valid_release(release: &str) -> bool {
    let (core, suffix) = release
        .split_once('-')
        .map_or((release, None), |(core, suffix)| (core, Some(suffix)));
    if suffix.is_some_and(|suffix| {
        suffix.is_empty()
            || !suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')
    }) {
        return false;
    }
    let mut parts = core.split('.');
    let (Some(major), Some(minor), Some(patch)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    [major, minor, patch]
        .iter()
        .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Strip an optional `sha256:` prefix and accept only 64 lowercase hex chars.
fn normalize_expected_hash(value: &str) -> Option<String> {
    let stripped = value.strip_prefix("sha256:").unwrap_or(value);
    if stripped.len() != EXPECTED_HASH_LEN {
        return None;
    }
    if !stripped
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return None;
    }
    Some(stripped.to_owned())
}

/// Stream `path` through SHA-256 and return the lowercase hex digest.
///
/// The open itself refuses a symlink and the opened handle is checked again,
/// so an entry swapped after the metadata check is never hashed.
fn hash_file(path: &Path) -> Result<String, PinError> {
    let unreadable = |error: std::io::Error| PinError::Unreadable {
        path: path.to_path_buf(),
        message: error.to_string(),
    };
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NOFOLLOW);
    let mut file = options.open(path).map_err(unreadable)?;
    if !file.metadata().map_err(unreadable)?.file_type().is_file() {
        return Err(PinError::NotRegularFile(path.to_path_buf()));
    }

    let mut hasher = Sha256::new();
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    loop {
        let read = file.read(&mut buffer).map_err(unreadable)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fixture release name: any three decimal numbers; none is special.
    const RELEASE: &str = "4.5.6";

    /// Compute a digest with `sha2` directly so tests never hardcode hashes.
    fn digest(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex::encode(hasher.finalize())
    }

    /// A syntactically valid lowercase hash for tests that fail earlier.
    fn valid_hash() -> String {
        "0".repeat(EXPECTED_HASH_LEN)
    }

    fn write_release(dir: &Path, release: &str, content: &[u8]) -> PathBuf {
        let path = dir.join(release);
        fs::write(&path, content).expect("release file should be written");
        path
    }

    #[test]
    fn matching_file_returns_exact_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        let content = b"pinned claude binary bytes";
        let path = write_release(dir.path(), RELEASE, content);
        let expected = digest(content);

        let result = pinned_claude_binary(dir.path(), RELEASE, &expected);

        assert_eq!(result, Ok(Some(path)));
    }

    #[test]
    fn matching_prerelease_keeps_exact_bytes_and_path_safety() {
        let dir = tempfile::tempdir().unwrap();
        let release = "4.5.6-rc.1";
        let content = b"prerelease bytes";
        let path = write_release(dir.path(), release, content);
        assert_eq!(
            pinned_claude_binary(dir.path(), release, &digest(content)),
            Ok(Some(path))
        );
        assert!(matches!(
            pinned_claude_binary(dir.path(), release, &valid_hash()),
            Err(PinError::HashMismatch { .. })
        ));
        for invalid in ["4.5.6-", "4.5.6-rc/../other", "4.5.6-rc\\other"] {
            assert!(matches!(
                pinned_claude_binary(dir.path(), invalid, &valid_hash()),
                Err(PinError::InvalidRelease(_))
            ));
        }
    }

    #[test]
    fn matching_hash_with_sha256_prefix_is_accepted() {
        let dir = tempfile::tempdir().expect("tempdir");
        let content = b"prefixed digest";
        let path = write_release(dir.path(), RELEASE, content);
        let expected = format!("sha256:{}", digest(content));

        let result = pinned_claude_binary(dir.path(), RELEASE, &expected);

        assert_eq!(result, Ok(Some(path)));
    }

    #[test]
    fn missing_release_file_returns_none() {
        let dir = tempfile::tempdir().expect("tempdir");

        let result = pinned_claude_binary(dir.path(), RELEASE, &valid_hash());

        assert_eq!(result, Ok(None));
    }

    #[test]
    fn wrong_content_reports_hash_mismatch_with_real_digest() {
        let dir = tempfile::tempdir().expect("tempdir");
        let content = b"actual on-disk content";
        let path = write_release(dir.path(), RELEASE, content);
        let expected = digest(b"some other content");

        let error = pinned_claude_binary(dir.path(), RELEASE, &expected)
            .expect_err("mismatched digest must fail");

        assert_eq!(
            error,
            PinError::HashMismatch {
                path,
                expected,
                actual: digest(content),
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlink_to_correct_file_is_rejected() {
        let dir = tempfile::tempdir().expect("tempdir");
        let content = b"symlinked claude binary";
        let target = write_release(dir.path(), "real-binary", content);
        let link = dir.path().join(RELEASE);
        std::os::unix::fs::symlink(&target, &link).expect("symlink should be created");
        let expected = digest(content);

        let error = pinned_claude_binary(dir.path(), RELEASE, &expected)
            .expect_err("symlink must not be accepted");

        assert_eq!(error, PinError::NotRegularFile(link));
    }

    #[test]
    fn directory_named_like_release_is_rejected() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join(RELEASE);
        fs::create_dir(&path).expect("directory should be created");

        let error = pinned_claude_binary(dir.path(), RELEASE, &valid_hash())
            .expect_err("directory must not be accepted");

        assert_eq!(error, PinError::NotRegularFile(path));
    }

    #[test]
    fn release_with_two_parts_is_invalid() {
        let dir = tempfile::tempdir().expect("tempdir");

        let result = pinned_claude_binary(dir.path(), "2.1", &valid_hash());

        assert_eq!(result, Err(PinError::InvalidRelease("2.1".to_owned())));
    }

    #[test]
    fn release_with_non_numeric_part_is_invalid() {
        let dir = tempfile::tempdir().expect("tempdir");

        let result = pinned_claude_binary(dir.path(), "2.1.x", &valid_hash());

        assert_eq!(result, Err(PinError::InvalidRelease("2.1.x".to_owned())));
    }

    #[test]
    fn release_with_path_traversal_is_invalid() {
        let dir = tempfile::tempdir().expect("tempdir");

        let result = pinned_claude_binary(dir.path(), "../4.5.6", &valid_hash());

        assert_eq!(result, Err(PinError::InvalidRelease("../4.5.6".to_owned())));
    }

    #[test]
    fn empty_release_is_invalid() {
        let dir = tempfile::tempdir().expect("tempdir");

        let result = pinned_claude_binary(dir.path(), "", &valid_hash());

        assert_eq!(result, Err(PinError::InvalidRelease(String::new())));
    }

    #[test]
    fn uppercase_hash_is_invalid() {
        let dir = tempfile::tempdir().expect("tempdir");
        let hash = "A".repeat(EXPECTED_HASH_LEN);

        let result = pinned_claude_binary(dir.path(), RELEASE, &hash);

        assert_eq!(result, Err(PinError::InvalidExpectedHash(hash)));
    }

    #[test]
    fn short_hash_is_invalid() {
        let dir = tempfile::tempdir().expect("tempdir");
        let hash = "a".repeat(EXPECTED_HASH_LEN - 1);

        let result = pinned_claude_binary(dir.path(), RELEASE, &hash);

        assert_eq!(result, Err(PinError::InvalidExpectedHash(hash)));
    }
}
