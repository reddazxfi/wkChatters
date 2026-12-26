//! Minimal file logger writing to `wkChatters.log` beside WA.exe.

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn log_line(msg: &str) {
    let _g = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = crate::paths::log_path();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[wkChatters] {msg}");
    }
}

pub fn log_error(msg: &str) {
    log_line(&format!("ERROR: {msg}"));
}
