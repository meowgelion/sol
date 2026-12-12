// app settings that aren't part of a project (theme, last opened file, ...).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct app_config {
    pub last_project: Option<String>,
    /// "system", "light", "dark" or "black"
    pub theme: String,
    /// "blue", "purple", "green", "orange", "pink" or "graphite"
    pub accent: String,
    pub snap_to_grid: bool,
}

impl Default for app_config {
    fn default() -> Self {
        Self { last_project: None, theme: "system".into(), accent: "blue".into(), snap_to_grid: true }
    }
}

fn config_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    }
    .map(|dir| dir.join("sol_ui"))
}

fn config_file() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("config.json"))
}

pub fn load() -> app_config {
    config_file()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(config: &app_config) {
    let Some(path) = config_file() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(config) {
        let _ = std::fs::write(path, text);
    }
}
