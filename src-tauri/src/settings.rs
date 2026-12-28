use crate::urls::{normalize_host, DEFAULT_HOST};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// PoC implementation guard. The production minimum interval is undecided.
pub const MIN_POLL_INTERVAL_SECS: u64 = 15;
pub const DEFAULT_POLL_INTERVAL_SECS: u64 = 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub host: String,
    #[serde(default)]
    pub api_key: String,
    pub poll_interval_secs: u64,
    #[serde(default)]
    pub first_run_test_notification: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            host: DEFAULT_HOST.to_string(),
            api_key: String::new(),
            poll_interval_secs: DEFAULT_POLL_INTERVAL_SECS,
            first_run_test_notification: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSettings {
    pub host: String,
    pub api_key_set: bool,
    pub poll_interval_secs: u64,
    pub first_run_test_notification: bool,
    pub min_poll_interval_secs: u64,
}

impl Settings {
    pub fn public_view(&self) -> PublicSettings {
        PublicSettings {
            host: self.host.clone(),
            api_key_set: !self.api_key.trim().is_empty(),
            poll_interval_secs: self.poll_interval_secs,
            first_run_test_notification: self.first_run_test_notification,
            min_poll_interval_secs: MIN_POLL_INTERVAL_SECS,
        }
    }

    pub fn validate_and_normalize(&mut self) -> Result<(), String> {
        self.host = normalize_host(&self.host).map_err(|err| err.to_string())?;
        if self.poll_interval_secs < MIN_POLL_INTERVAL_SECS {
            return Err(format!(
                "ポーリング間隔は {MIN_POLL_INTERVAL_SECS} 秒以上にしてください"
            ));
        }
        Ok(())
    }
}

pub fn data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("BACKLOG_NOTIFY_DATA_DIR") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    dirs_fallback()
}

fn dirs_fallback() -> PathBuf {
    if let Some(base) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(base).join("backlog-os-notify");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("backlog-os-notify");
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("backlog-os-notify");
    }
    PathBuf::from(".backlog-os-notify")
}

pub fn settings_path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

pub fn state_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

pub fn load_settings(dir: &Path) -> Settings {
    let path = settings_path(dir);
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let raw = serde_json::to_string_pretty(settings).map_err(|err| err.to_string())?;
    fs::write(settings_path(dir), raw).map_err(|err| err.to_string())
}

pub fn api_base_override() -> Option<String> {
    std::env::var("BACKLOG_NOTIFY_API_BASE")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn resolve_api_key(stored: &str, provided: &str) -> String {
    if provided.trim().is_empty() {
        stored.to_string()
    } else {
        provided.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_interval_below_guard() {
        let mut settings = Settings {
            poll_interval_secs: 5,
            ..Settings::default()
        };
        let err = settings.validate_and_normalize().unwrap_err();
        assert!(err.contains("15"));
    }

    #[test]
    fn default_host_and_interval() {
        let settings = Settings::default();
        assert_eq!(settings.host, DEFAULT_HOST);
        assert_eq!(settings.poll_interval_secs, 60);
    }
}
