//! Session logging: appends notable voice events to a per-session log file so
//! tuning sessions can be reviewed after closing the game.
//!
//! One file is written per run under `logs/`, named with a UTC timestamp, so
//! every session is preserved instead of being overwritten. The oldest sessions
//! beyond [`MAX_SESSION_LOGS`] are pruned at startup to bound disk use.
//!
//! This is best-effort and never fatal: if the log path cannot be written, the
//! game simply continues. Paths are relative to the working directory (run from
//! the project root).

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Directory (relative to the working directory) holding session logs.
pub const LOG_DIR: &str = "logs";

/// Maximum number of session logs kept on disk; the oldest are pruned.
pub const MAX_SESSION_LOGS: usize = 20;

/// The active session's log file, set once when the session starts.
static ACTIVE_LOG: OnceLock<PathBuf> = OnceLock::new();

/// The active session's log path, or `None` before [`start_session`] runs.
pub fn session_log_path() -> Option<&'static Path> {
    ACTIVE_LOG.get().map(PathBuf::as_path)
}

/// Starts a fresh, timestamped session log and prunes old sessions.
///
/// Best-effort: a failure to create the file simply disables session logging.
pub fn start_session() {
    let dir = Path::new(LOG_DIR);
    let _ = std::fs::create_dir_all(dir);

    let path = unique_session_path(dir, SystemTime::now());
    if std::fs::File::create(&path).is_err() {
        return;
    }
    let _ = ACTIVE_LOG.set(path);
    prune_old_sessions(dir);
}

/// Appends a line to the active session log (best-effort).
pub fn log_to_session(line: &str) {
    let Some(path) = ACTIVE_LOG.get() else {
        return;
    };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

/// Builds a unique `logs/session-<stamp>.log` path.
///
/// The stamp is UTC and lexicographically sortable, so filenames sort in
/// chronological order. Same-second collisions get a numeric suffix.
fn unique_session_path(dir: &Path, now: SystemTime) -> PathBuf {
    let stamp = format_timestamp(now);
    let mut path = dir.join(format!("session-{stamp}.log"));
    let mut suffix = 1;
    while path.exists() {
        path = dir.join(format!("session-{stamp}-{suffix}.log"));
        suffix += 1;
    }
    path
}

/// Formats a time as a filesystem-safe, sortable UTC stamp (`YYYYMMDD-HHMMSSZ`).
fn format_timestamp(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (year, month, day, hour, minute, second) = civil_from_unix(secs);
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}Z")
}

/// Converts Unix seconds into a UTC civil date/time.
///
/// Uses Howard Hinnant's `civil_from_days` algorithm.
fn civil_from_unix(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = (rem / 3_600) as u32;
    let minute = ((rem % 3_600) / 60) as u32;
    let second = (rem % 60) as u32;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    if month <= 2 {
        year += 1;
    }
    (year, month, day, hour, minute, second)
}

/// Removes the oldest session logs beyond [`MAX_SESSION_LOGS`].
fn prune_old_sessions(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut sessions: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_session_log(path))
        .collect();
    if sessions.len() <= MAX_SESSION_LOGS {
        return;
    }
    sessions.sort();
    let remove = sessions.len() - MAX_SESSION_LOGS;
    for path in sessions.into_iter().take(remove) {
        let _ = std::fs::remove_file(path);
    }
}

/// Whether `path` is a session log file (`session-*.log`).
fn is_session_log(path: &Path) -> bool {
    path.is_file()
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.starts_with("session-") && name.ends_with(".log"))
            .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn civil_from_unix_epoch() {
        assert_eq!(civil_from_unix(0), (1970, 1, 1, 0, 0, 0));
    }

    #[test]
    fn civil_from_unix_handles_leap_day() {
        // 2020-02-29T12:34:56Z
        assert_eq!(civil_from_unix(1_582_979_696), (2020, 2, 29, 12, 34, 56));
    }

    #[test]
    fn format_timestamp_is_sortable_utc() {
        let time = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        assert_eq!(format_timestamp(time), "20200913-122640Z");
    }

    #[test]
    fn unique_session_path_adds_suffix_on_collision() {
        let dir = std::env::temp_dir().join(format!("simulacrum-log-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let now = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        let first = unique_session_path(&dir, now);
        std::fs::File::create(&first).unwrap();
        let second = unique_session_path(&dir, now);

        assert_ne!(first, second);
        assert_eq!(
            second.file_name().unwrap().to_str().unwrap(),
            "session-20200913-122640Z-1.log"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
