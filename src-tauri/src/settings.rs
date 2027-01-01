use crate::backlog::Notification;
use crate::storage::{read_json, write_json};
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::Theme;

pub const MIN_POLL_INTERVAL_SECS: u64 = 10;
pub const DEFAULT_POLL_INTERVAL_SECS: u64 = 10;
const SETTINGS_FILE: &str = "settings.json";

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

/// 課題の担当者になったお知らせを通知するか。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AssignedNotice {
    Off,
    /// `since`（UNIX 秒）より前に作られたお知らせは、オフの間に届いたものなので通知しない。
    On { since: i64 },
}

impl Default for AssignedNotice {
    fn default() -> Self {
        Self::On { since: 0 }
    }
}

impl AssignedNotice {
    pub fn is_on(self) -> bool {
        matches!(self, Self::On { .. })
    }

    pub fn switched(self, on: bool, now: i64) -> Self {
        match (self, on) {
            (_, false) => Self::Off,
            (Self::Off, true) => Self::On { since: now },
            (Self::On { .. }, true) => self,
        }
    }

    pub fn allows(self, item: &Notification) -> bool {
        if !item.is_plain_assignment() {
            return true;
        }
        match self {
            Self::Off => false,
            Self::On { since } => item
                .created
                .as_deref()
                .and_then(|created| DateTime::parse_from_rfc3339(created).ok())
                .is_none_or(|created| created.timestamp() >= since),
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
    #[serde(default)]
    pub assigned_notice: AssignedNotice,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            host: String::new(),
            api_key: String::new(),
            poll_interval_secs: DEFAULT_POLL_INTERVAL_SECS,
            appearance: Appearance::default(),
            assigned_notice: AssignedNotice::default(),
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
    pub notify_assigned: bool,
}

impl Settings {
    pub fn public_view(&self) -> PublicSettings {
        PublicSettings {
            host: self.host.clone(),
            api_key_set: !self.api_key.trim().is_empty(),
            poll_interval_secs: self.poll_interval_secs,
            min_poll_interval_secs: MIN_POLL_INTERVAL_SECS,
            notify_assigned: self.assigned_notice.is_on(),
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

/// 普段の設定と分けて動かすときの保存先。
pub fn custom_data_dir() -> Option<PathBuf> {
    std::env::var("BACKLOG_NOTIFY_DATA_DIR")
        .ok()
        .filter(|custom| !custom.trim().is_empty())
        .map(PathBuf::from)
}

pub fn data_dir() -> PathBuf {
    custom_data_dir().unwrap_or_else(dirs_fallback)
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

pub fn load_settings(dir: &Path) -> Settings {
    read_json(dir, SETTINGS_FILE)
}

pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), String> {
    write_json(dir, SETTINGS_FILE, settings)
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
    use std::fs;

    #[test]
    fn rejects_interval_below_guard() {
        assert!(validate_poll_interval(9).unwrap_err().contains("10"));
        assert!(validate_poll_interval(10).is_ok());
    }

    #[test]
    fn settings_file_of_older_version_keeps_other_values() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(SETTINGS_FILE),
            r#"{"host":"example.backlog.jp","pollIntervalSecs":180}"#,
        )
        .unwrap();
        let settings = load_settings(dir.path());
        assert_eq!(settings.host, "example.backlog.jp");
        assert_eq!(settings.poll_interval_secs, 180);
        assert_eq!(settings.appearance, Appearance::System);
        assert!(settings.assigned_notice.is_on());
    }

    #[test]
    fn api_key_is_not_written_to_settings_file() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings {
            api_key: "test-api-key-not-real".into(),
            ..Settings::default()
        };
        save_settings(dir.path(), &settings).unwrap();
        let raw = fs::read_to_string(dir.path().join(SETTINGS_FILE)).unwrap();
        assert!(!raw.contains("test-api-key-not-real"));
    }

    #[cfg(not(feature = "api-base-override"))]
    #[test]
    fn api_base_env_is_ignored_without_feature() {
        std::env::set_var("BACKLOG_NOTIFY_API_BASE", "http://127.0.0.1:9");
        assert_eq!(api_base_override(), None);
    }

    #[test]
    fn appearance_matches_typescript_union() {
        let source = include_str!("../../src/types.ts");
        let union = source
            .split_once("export type Appearance =")
            .and_then(|(_, rest)| rest.split_once(';'))
            .expect("src/types.ts の Appearance")
            .0;
        let ts_values: std::collections::HashSet<String> =
            union.split('"').skip(1).step_by(2).map(str::to_owned).collect();
        let rust_values: std::collections::HashSet<String> = [
            Appearance::System,
            Appearance::Light,
            Appearance::Dark,
        ]
        .into_iter()
        .map(|value| {
            match value {
                Appearance::System | Appearance::Light | Appearance::Dark => {}
            }
            serde_json::from_value(serde_json::to_value(value).unwrap()).unwrap()
        })
        .collect();
        assert_eq!(rust_values, ts_values);
    }
}
