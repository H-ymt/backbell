use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Theme;

/// PoC implementation guard. The production minimum interval is undecided.
pub const MIN_POLL_INTERVAL_SECS: u64 = 15;
pub const DEFAULT_POLL_INTERVAL_SECS: u64 = 60;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    /// `None` は OS の設定に従う。
    pub fn theme(self) -> Option<Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(Theme::Light),
            Self::Dark => Some(Theme::Dark),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub host: String,
    /// キーチェーンから読む。ファイルには書かない。
    #[serde(skip)]
    pub api_key: String,
    pub poll_interval_secs: u64,
    #[serde(default)]
    pub appearance: Appearance,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            host: String::new(),
            api_key: String::new(),
            poll_interval_secs: DEFAULT_POLL_INTERVAL_SECS,
            appearance: Appearance::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSettings {
    pub host: String,
    pub api_key_set: bool,
    pub poll_interval_secs: u64,
    pub min_poll_interval_secs: u64,
}

impl Settings {
    pub fn public_view(&self) -> PublicSettings {
        PublicSettings {
            host: self.host.clone(),
            api_key_set: !self.api_key.trim().is_empty(),
            poll_interval_secs: self.poll_interval_secs,
            min_poll_interval_secs: MIN_POLL_INTERVAL_SECS,
        }
    }
}

pub fn validate_poll_interval(secs: u64) -> Result<(), String> {
    if secs < MIN_POLL_INTERVAL_SECS {
        return Err(format!(
            "確認間隔は {MIN_POLL_INTERVAL_SECS} 秒以上にしてください"
        ));
    }
    Ok(())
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
        return PathBuf::from(base).join("backbell");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("backbell");
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("backbell");
    }
    PathBuf::from(".backbell")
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
    if !cfg!(feature = "api-base-override") {
        return None;
    }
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
        assert!(validate_poll_interval(14).unwrap_err().contains("15"));
        assert!(validate_poll_interval(15).is_ok());
    }

    #[test]
    fn settings_file_without_appearance_keeps_other_values() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            settings_path(dir.path()),
            r#"{"host":"example.backlog.jp","pollIntervalSecs":180}"#,
        )
        .unwrap();
        let settings = load_settings(dir.path());
        assert_eq!(settings.host, "example.backlog.jp");
        assert_eq!(settings.poll_interval_secs, 180);
        assert_eq!(settings.appearance, Appearance::System);
    }

    #[test]
    fn api_key_is_not_written_to_settings_file() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings {
            api_key: "test-api-key-not-real".into(),
            ..Settings::default()
        };
        save_settings(dir.path(), &settings).unwrap();
        let raw = fs::read_to_string(settings_path(dir.path())).unwrap();
        assert!(!raw.contains("test-api-key-not-real"));
    }

    #[cfg(not(feature = "api-base-override"))]
    #[test]
    fn api_base_env_is_ignored_without_feature() {
        std::env::set_var("BACKLOG_NOTIFY_API_BASE", "http://127.0.0.1:9");
        assert_eq!(api_base_override(), None);
    }
}
