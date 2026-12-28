use crate::backlog::{unread_only, BacklogClient, Notification, NotificationItem};
use crate::dedup::{DedupResult, DedupState};
use crate::error::ApiError;
use crate::settings::{api_base_override, load_settings, state_path, Settings};
use crate::urls::notification_target_url;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    #[serde(default)]
    pub dedup: DedupState,
    #[serde(default)]
    pub paused: bool,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            dedup: DedupState::default(),
            paused: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub kind: String,
    pub message: String,
    pub paused: bool,
    pub last_checked_at: Option<String>,
    pub unread_count: usize,
    pub tray_label: String,
}

impl Default for AppStatus {
    fn default() -> Self {
        Self {
            kind: "idle".into(),
            message: "待機中".into(),
            paused: false,
            last_checked_at: None,
            unread_count: 0,
            tray_label: "待機中".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PollOutcome {
    pub unread: Vec<Notification>,
    pub new_notifications: Vec<Notification>,
    pub baseline_recorded: bool,
    pub emit_first_run_test: bool,
}

pub fn load_persisted_state(dir: &Path) -> PersistedState {
    match fs::read_to_string(state_path(dir)) {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        Err(_) => PersistedState::default(),
    }
}

pub fn save_persisted_state(dir: &Path, state: &PersistedState) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let raw = serde_json::to_string_pretty(state).map_err(|err| err.to_string())?;
    fs::write(state_path(dir), raw).map_err(|err| err.to_string())
}

pub fn status_from_error(error: &ApiError, paused: bool) -> AppStatus {
    AppStatus {
        kind: error.kind().into(),
        message: error.to_string(),
        paused,
        last_checked_at: Some(now_label()),
        unread_count: 0,
        tray_label: tray_label_for(error.kind(), paused),
    }
}

pub fn tray_label_for(kind: &str, paused: bool) -> String {
    if paused {
        return "一時停止中".into();
    }
    match kind {
        "ok" => "監視中".into(),
        "polling" => "確認中".into(),
        "missing_key" => "APIキー未設定".into(),
        "auth_error" => "認証エラー".into(),
        "network_error" => "ネットワークエラー".into(),
        "rate_limited" => "レート制限".into(),
        "error" => "エラー".into(),
        _ => "待機中".into(),
    }
}

pub fn now_label() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn to_items(host: &str, notifications: &[Notification]) -> Vec<NotificationItem> {
    notifications
        .iter()
        .map(|item| NotificationItem {
            id: item.id,
            already_read: item.already_read,
            reason: item.reason,
            summary: item.summary_text(),
            issue_key: item.issue_key().map(ToOwned::to_owned),
            url: notification_target_url(host, item).unwrap_or_else(|_| format!("https://{host}/")),
            created: item.created.clone(),
            sender_name: item.sender.as_ref().and_then(|sender| sender.name.clone()),
            body: item
                .comment
                .as_ref()
                .and_then(|comment| comment.content.clone())
                .filter(|content| !content.is_empty())
                .map(|content| content.chars().take(120).collect()),
        })
        .collect()
}

pub async fn poll_once(
    client: &BacklogClient,
    settings: &Settings,
    dedup: &mut DedupState,
) -> Result<PollOutcome, ApiError> {
    if settings.api_key.trim().is_empty() {
        return Err(ApiError::MissingApiKey);
    }
    let fetched = client
        .fetch_notifications(&settings.host, &settings.api_key)
        .await?;
    let unread = unread_only(fetched);
    let first_baseline = !dedup.baseline_done;
    let DedupResult {
        baseline_recorded,
        new_notifications,
    } = dedup.apply(&unread);
    Ok(PollOutcome {
        unread,
        new_notifications,
        baseline_recorded,
        emit_first_run_test: first_baseline && settings.first_run_test_notification,
    })
}

pub struct RuntimeState {
    pub settings: Settings,
    pub persisted: PersistedState,
    pub status: AppStatus,
    pub recent: Vec<NotificationItem>,
    pub client: BacklogClient,
    pub data_dir: std::path::PathBuf,
}

impl RuntimeState {
    pub fn new(data_dir: std::path::PathBuf) -> Result<Self, ApiError> {
        let settings = load_settings(&data_dir);
        let persisted = load_persisted_state(&data_dir);
        let client = BacklogClient::new(api_base_override())?;
        let mut status = AppStatus::default();
        status.paused = persisted.paused;
        if persisted.paused {
            status.kind = "paused".into();
            status.message = "ポーリングを一時停止しています".into();
            status.tray_label = tray_label_for("paused", true);
        } else if settings.api_key.trim().is_empty() {
            status.kind = "missing_key".into();
            status.message = "APIキーが設定されていません".into();
            status.tray_label = tray_label_for("missing_key", false);
        }
        Ok(Self {
            settings,
            persisted,
            status,
            recent: Vec::new(),
            client,
            data_dir,
        })
    }
}

pub type SharedState = Arc<Mutex<RuntimeState>>;

pub fn notification_title(item: &Notification) -> String {
    match item.issue_key() {
        Some(key) => format!("Backlog: {key}"),
        None => "Backlog お知らせ".into(),
    }
}

pub fn notification_body(item: &Notification) -> String {
    item.summary_text()
}
