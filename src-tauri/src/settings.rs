use crate::backlog::Notification;
use crate::storage::{read_json, write_json};
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::Theme;

const SETTINGS_FILE: &str = "settings.json";

/// 確認間隔の選択肢。値は秒数。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(from = "u64", into = "u64")]
pub enum PollInterval {
    #[default]
    TenSeconds = 10,
    ThirtySeconds = 30,
    OneMinute = 60,
    ThreeMinutes = 180,
    FiveMinutes = 300,
}

impl PollInterval {
    pub fn as_secs(self) -> u64 {
        self as u64
    }
}

impl From<PollInterval> for u64 {
    fn from(interval: PollInterval) -> Self {
        interval.as_secs()
    }
}

/// 選択肢にない秒数は、それより長い直近の選択肢に寄せる。失敗にすると、設定ファイル全体が初期値に戻る。
impl From<u64> for PollInterval {
    fn from(secs: u64) -> Self {
        match secs {
            0..=10 => Self::TenSeconds,
            11..=30 => Self::ThirtySeconds,
            31..=60 => Self::OneMinute,
            61..=180 => Self::ThreeMinutes,
            _ => Self::FiveMinutes,
        }
    }
}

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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub host: String,
    /// キーチェーンから読む。ファイルには書かない。
    #[serde(skip)]
    pub api_key: String,
    pub poll_interval_secs: PollInterval,
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default)]
    pub assigned_notice: AssignedNotice,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSettings {
    pub host: String,
    pub api_key_set: bool,
    pub poll_interval_secs: PollInterval,
    pub notify_assigned: bool,
}

impl Settings {
    pub fn public_view(&self) -> PublicSettings {
        PublicSettings {
            host: self.host.clone(),
            api_key_set: !self.api_key.trim().is_empty(),
            poll_interval_secs: self.poll_interval_secs,
            notify_assigned: self.assigned_notice.is_on(),
        }
    }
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
    fn interval_outside_choices_is_rounded_up_without_losing_other_values() {
        let dir = tempfile::tempdir().unwrap();
        for (saved, expected) in [(45, 60), (200, 300), (900, 300)] {
            fs::write(
                dir.path().join(SETTINGS_FILE),
                format!(r#"{{"host":"example.backlog.jp","pollIntervalSecs":{saved}}}"#),
            )
            .unwrap();
            let settings = load_settings(dir.path());
            assert_eq!(settings.host, "example.backlog.jp");
            assert_eq!(settings.poll_interval_secs.as_secs(), expected);
        }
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
        assert_eq!(settings.poll_interval_secs, PollInterval::ThreeMinutes);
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
