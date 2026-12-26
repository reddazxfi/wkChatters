//! Paths relative to the host WA.exe directory.

use std::path::PathBuf;
use std::sync::OnceLock;

static BASE_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn base_dir() -> &'static PathBuf {
    BASE_DIR.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
    })
}

pub fn ini_path() -> PathBuf {
    base_dir().join("wkChatters.ini")
}

pub fn log_path() -> PathBuf {
    base_dir().join("wkChatters.log")
}

pub fn custom_emotes_dir() -> PathBuf {
    base_dir().join("wkChatters").join("emotes")
}

pub fn custom_sounds_dir() -> PathBuf {
    base_dir().join("wkChatters").join("sounds")
}
