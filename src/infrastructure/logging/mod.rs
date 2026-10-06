//! Session logging: appends notable voice events to a file so tuning sessions
//! can be reviewed after closing the game.
//!
//! This is best-effort and never fatal: if the log path cannot be written, the
//! game simply continues. The path is relative to the working directory (run
//! from the project root).

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

/// Where session logs are written.
pub fn session_log_path() -> PathBuf {
    PathBuf::from("target/session.log")
}

/// Starts a fresh session log, truncating any previous run.
pub fn start_session() {
    let _ = std::fs::create_dir_all("target");
    let _ = std::fs::File::create(session_log_path());
}

/// Appends a line to the session log (best-effort).
pub fn log_to_session(line: &str) {
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(session_log_path())
    {
        let _ = writeln!(file, "{line}");
    }
}