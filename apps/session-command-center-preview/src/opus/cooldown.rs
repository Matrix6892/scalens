//! Persistent provider cooldown: `provider-cooldown.json`.
//!
//! An HTTP 429 from the subscription provider pauses new calls until the stored
//! `until` passes. The record lives in the bridge state directory, so the pause
//! survives a process restart; a successful call clears it. This module is pure
//! state handling: it never waits, calls the provider or launches anything.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{DateTime, TimeDelta, Utc};

/// The shortest pause any 429 can produce.
pub const MIN_COOLDOWN_SECONDS: u64 = 30;
/// The first pause of a backoff sequence without a usable `Retry-After`.
pub const DEFAULT_COOLDOWN_SECONDS: u64 = 120;
/// The longest pause any 429 can produce.
pub const MAX_COOLDOWN_SECONDS: u64 = 900;
/// The file, inside the bridge state directory, that stores the pause.
pub const COOLDOWN_FILE: &str = "provider-cooldown.json";

const SCHEMA_VERSION: u32 = 1;

/// One stored provider pause, as written to [`COOLDOWN_FILE`].
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderCooldown {
    /// Always 1; an unknown version is refused as corrupt.
    pub schema_version: u32,
    /// Why the pause was recorded, e.g. `subscription_usage_rate_limited`.
    pub reason: String,
    /// When the 429 was observed.
    pub observed_at: DateTime<Utc>,
    /// The pause ends strictly after this instant.
    pub until: DateTime<Utc>,
    /// The stored pause length in seconds.
    pub cooldown_seconds: u64,
    /// 1 for the first 429 after a clear; grows while 429s continue.
    pub consecutive: u32,
}

/// Why the cooldown state could not be read or written.
#[derive(Debug, PartialEq, Eq)]
pub enum CooldownError {
    /// The state file exists but cannot be read.
    Unreadable { path: PathBuf, message: String },
    /// The state file is not valid cooldown state; it is never replaced.
    Corrupt { path: PathBuf, message: String },
    /// The state file cannot be written, renamed or removed.
    Unwritable { path: PathBuf, message: String },
}

/// The pause in seconds for one 429: a plain number of seconds in
/// `retry_after`, otherwise exponential backoff past
/// [`DEFAULT_COOLDOWN_SECONDS`], always inside
/// `[MIN_COOLDOWN_SECONDS, MAX_COOLDOWN_SECONDS]`.
pub fn cooldown_seconds(retry_after: Option<&str>, consecutive: u32) -> u64 {
    let trimmed = match retry_after {
        Some(value) => value.trim_matches(|ch: char| ch.is_ascii_whitespace()),
        None => "",
    };
    if !trimmed.is_empty()
        && trimmed.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(seconds) = trimmed.parse::<u64>()
    {
        return seconds.clamp(MIN_COOLDOWN_SECONDS, MAX_COOLDOWN_SECONDS);
    }
    let attempt = consecutive.max(1);
    let exponent = attempt.saturating_sub(1).min(63);
    DEFAULT_COOLDOWN_SECONDS
        .saturating_mul(1u64 << exponent)
        .min(MAX_COOLDOWN_SECONDS)
}

/// The stored pause while `now` is still strictly before its `until`.
///
/// `Ok(None)` means there is no pause: the file is absent or the record
/// expired. An unreadable or unrecognized record is an error, never `None`.
pub fn active_cooldown(
    state_dir: &Path,
    now: DateTime<Utc>,
) -> Result<Option<ProviderCooldown>, CooldownError> {
    Ok(read_cooldown(state_dir)?.filter(|record| now < record.until))
}

/// Record one observed 429 and return the stored record.
///
/// The previous record, even an expired one, decides `consecutive`; a corrupt
/// previous record is refused unchanged.
pub fn record_rate_limit(
    state_dir: &Path,
    now: DateTime<Utc>,
    retry_after: Option<&str>,
    reason: &str,
) -> Result<ProviderCooldown, CooldownError> {
    let previous = read_cooldown(state_dir)?;
    let consecutive = previous.map_or(1, |record| record.consecutive.saturating_add(1));
    let seconds = cooldown_seconds(retry_after, consecutive);
    let record = ProviderCooldown {
        schema_version: SCHEMA_VERSION,
        reason: reason.to_owned(),
        observed_at: now,
        until: now + TimeDelta::seconds(seconds as i64),
        cooldown_seconds: seconds,
        consecutive,
    };
    write_cooldown(state_dir, &record)?;
    Ok(record)
}

/// Clear the pause after a successful provider call; an absent file is fine.
pub fn clear_cooldown(state_dir: &Path) -> Result<(), CooldownError> {
    let path = state_dir.join(COOLDOWN_FILE);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(CooldownError::Unwritable {
            path,
            message: format!("cannot remove the provider cooldown file: {cause}"),
        }),
    }
}

/// Read the stored record; anything that is not exactly this state is refused.
fn read_cooldown(state_dir: &Path) -> Result<Option<ProviderCooldown>, CooldownError> {
    let path = state_dir.join(COOLDOWN_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(cause) => {
            return Err(CooldownError::Unreadable {
                path,
                message: format!("cannot read the provider cooldown file: {cause}"),
            });
        }
    };
    let record: ProviderCooldown =
        serde_json::from_slice(&bytes).map_err(|cause| CooldownError::Corrupt {
            path: path.clone(),
            message: format!("is not provider cooldown state: {cause}"),
        })?;
    if record.schema_version != SCHEMA_VERSION {
        return Err(CooldownError::Corrupt {
            path,
            message: format!(
                "records unsupported schema version {}; expected {SCHEMA_VERSION}",
                record.schema_version
            ),
        });
    }
    Ok(Some(record))
}

/// Store the record atomically: a private temporary in `state_dir` is renamed
/// onto the final path, so a reader never sees a partial file.
fn write_cooldown(state_dir: &Path, record: &ProviderCooldown) -> Result<(), CooldownError> {
    let path = state_dir.join(COOLDOWN_FILE);
    fs::create_dir_all(state_dir).map_err(|cause| unwritable(&path, cause))?;
    let bytes = serde_json::to_vec_pretty(record).map_err(|cause| unwritable(&path, cause))?;
    let temporary = temporary_path(state_dir);
    let stored = write_private(&temporary, &bytes).and_then(|()| fs::rename(&temporary, &path));
    if stored.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    stored.map_err(|cause| unwritable(&path, cause))
}

/// A unique sibling name for the atomic write; it stays in `state_dir` so the
/// rename cannot cross a filesystem boundary.
fn temporary_path(state_dir: &Path) -> PathBuf {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    state_dir.join(format!(
        ".{COOLDOWN_FILE}.{}.{sequence}.tmp",
        std::process::id()
    ))
}

/// Write a new file that only its owner can read; the caller renames it.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Build the write failure for `path`.
fn unwritable(path: &Path, cause: impl std::fmt::Display) -> CooldownError {
    CooldownError::Unwritable {
        path: path.to_path_buf(),
        message: format!("cannot store the provider cooldown file: {cause}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const REASON: &str = "subscription_usage_rate_limited";

    fn instant(offset_seconds: i64) -> DateTime<Utc> {
        let base = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .expect("a fixed RFC 3339 instant")
            .with_timezone(&Utc);
        base + TimeDelta::seconds(offset_seconds)
    }

    fn record(dir: &Path, now: DateTime<Utc>, retry_after: Option<&str>) -> ProviderCooldown {
        record_rate_limit(dir, now, retry_after, REASON).expect("a recorded rate limit")
    }

    #[test]
    fn retry_after_seconds_are_used() {
        assert_eq!(cooldown_seconds(Some("45"), 1), 45);
    }

    #[test]
    fn retry_after_below_the_minimum_is_clamped() {
        assert_eq!(cooldown_seconds(Some("5"), 1), MIN_COOLDOWN_SECONDS);
    }

    #[test]
    fn retry_after_above_the_maximum_is_clamped() {
        assert_eq!(cooldown_seconds(Some("100000"), 4), MAX_COOLDOWN_SECONDS);
    }

    #[test]
    fn retry_after_is_trimmed_before_parsing() {
        assert_eq!(cooldown_seconds(Some(" 60 "), 1), 60);
    }

    #[test]
    fn backoff_doubles_with_each_consecutive_rate_limit() {
        let backoff: Vec<u64> = (1..=4).map(|n| cooldown_seconds(None, n)).collect();
        assert_eq!(backoff, vec![120, 240, 480, 900]);
    }

    #[test]
    fn backoff_treats_zero_consecutive_as_the_first_rate_limit() {
        assert_eq!(cooldown_seconds(None, 0), DEFAULT_COOLDOWN_SECONDS);
    }

    #[test]
    fn backoff_never_overflows_for_u32_max() {
        assert_eq!(cooldown_seconds(None, u32::MAX), MAX_COOLDOWN_SECONDS);
    }

    #[test]
    fn an_http_date_retry_after_falls_back_to_backoff() {
        assert_eq!(
            cooldown_seconds(Some("Wed, 21 Oct 2015 07:28:00 GMT"), 2),
            240
        );
    }

    #[test]
    fn a_negative_retry_after_falls_back_to_backoff() {
        assert_eq!(cooldown_seconds(Some("-5"), 1), DEFAULT_COOLDOWN_SECONDS);
    }

    #[test]
    fn a_digit_overflow_falls_back_to_backoff() {
        assert_eq!(
            cooldown_seconds(Some("99999999999999999999"), 1),
            DEFAULT_COOLDOWN_SECONDS
        );
    }

    #[test]
    fn a_blank_retry_after_falls_back_to_backoff() {
        assert_eq!(cooldown_seconds(Some("  "), 1), DEFAULT_COOLDOWN_SECONDS);
    }

    #[test]
    fn an_absent_file_has_no_active_cooldown() {
        let dir = tempdir().unwrap();
        assert_eq!(active_cooldown(dir.path(), instant(0)).unwrap(), None);
    }

    #[test]
    fn clearing_an_absent_cooldown_is_ok() {
        let dir = tempdir().unwrap();
        assert_eq!(clear_cooldown(dir.path()), Ok(()));
    }

    #[test]
    fn a_recorded_rate_limit_round_trips_through_the_file() {
        let dir = tempdir().unwrap();
        let now = instant(0);
        let stored = record(dir.path(), now, Some("60"));
        assert_eq!(
            stored,
            ProviderCooldown {
                schema_version: 1,
                reason: REASON.to_owned(),
                observed_at: now,
                until: now + TimeDelta::seconds(60),
                cooldown_seconds: 60,
                consecutive: 1,
            }
        );
        let bytes = fs::read(dir.path().join(COOLDOWN_FILE)).unwrap();
        assert_eq!(
            serde_json::from_slice::<ProviderCooldown>(&bytes).unwrap(),
            stored
        );
    }

    #[test]
    fn a_cooldown_is_active_before_its_until() {
        let dir = tempdir().unwrap();
        let now = instant(0);
        let stored = record(dir.path(), now, Some("60"));
        assert_eq!(
            active_cooldown(dir.path(), now + TimeDelta::seconds(59)).unwrap(),
            Some(stored)
        );
    }

    #[test]
    fn a_cooldown_is_inactive_at_its_until() {
        let dir = tempdir().unwrap();
        let now = instant(0);
        record(dir.path(), now, Some("60"));
        assert_eq!(
            active_cooldown(dir.path(), now + TimeDelta::seconds(60)).unwrap(),
            None
        );
    }

    #[test]
    fn consecutive_records_increment_consecutive() {
        let dir = tempdir().unwrap();
        let now = instant(0);
        record(dir.path(), now, Some("60"));
        assert_eq!(record(dir.path(), now, Some("60")).consecutive, 2);
    }

    #[test]
    fn clearing_resets_consecutive() {
        let dir = tempdir().unwrap();
        let now = instant(0);
        record(dir.path(), now, Some("60"));
        clear_cooldown(dir.path()).unwrap();
        assert_eq!(record(dir.path(), now, Some("60")).consecutive, 1);
    }

    #[test]
    fn an_expired_record_still_increments_consecutive() {
        let dir = tempdir().unwrap();
        let now = instant(0);
        record(dir.path(), now, Some("30"));
        let later = now + TimeDelta::seconds(31);
        assert_eq!(active_cooldown(dir.path(), later).unwrap(), None);
        assert_eq!(record(dir.path(), later, Some("30")).consecutive, 2);
    }

    #[test]
    fn a_corrupt_file_fails_closed_and_is_never_replaced() {
        let dir = tempdir().unwrap();
        let path = dir.path().join(COOLDOWN_FILE);
        fs::write(&path, "{\"x\":1}").unwrap();
        assert!(matches!(
            active_cooldown(dir.path(), instant(0)),
            Err(CooldownError::Corrupt { .. })
        ));
        assert!(matches!(
            record_rate_limit(dir.path(), instant(0), Some("60"), REASON),
            Err(CooldownError::Corrupt { .. })
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"x\":1}");
    }

    #[test]
    fn an_unknown_schema_version_is_corrupt() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join(COOLDOWN_FILE),
            r#"{"schema_version":2,"reason":"r","observed_at":"2026-01-01T00:00:00Z",
                "until":"2026-01-01T00:02:00Z","cooldown_seconds":120,"consecutive":1}"#,
        )
        .unwrap();
        assert!(matches!(
            active_cooldown(dir.path(), instant(0)),
            Err(CooldownError::Corrupt { .. })
        ));
    }

    #[test]
    fn an_unknown_field_is_corrupt() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join(COOLDOWN_FILE),
            r#"{"schema_version":1,"reason":"r","observed_at":"2026-01-01T00:00:00Z",
                "until":"2026-01-01T00:02:00Z","cooldown_seconds":120,"consecutive":1,
                "extra":true}"#,
        )
        .unwrap();
        assert!(matches!(
            active_cooldown(dir.path(), instant(0)),
            Err(CooldownError::Corrupt { .. })
        ));
    }

    #[test]
    fn recording_creates_a_missing_state_directory() {
        let dir = tempdir().unwrap();
        let state_dir = dir.path().join("state");
        assert_eq!(
            record_rate_limit(&state_dir, instant(0), Some("60"), REASON)
                .unwrap()
                .consecutive,
            1
        );
        assert!(state_dir.join(COOLDOWN_FILE).is_file());
    }

    #[cfg(unix)]
    #[test]
    fn the_stored_file_is_private() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempdir().unwrap();
        record(dir.path(), instant(0), Some("60"));
        let mode = fs::metadata(dir.path().join(COOLDOWN_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
