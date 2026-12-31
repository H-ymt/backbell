use crate::backlog::{reason_label, unread_only, BacklogClient, Notification, NotificationItem};
use crate::dedup::{DedupResult, DedupState};
use crate::error::ApiError;
use crate::reminder::{RemindWhen, Reminder, Reminders};
use crate::settings::{api_base_override, load_settings, save_settings, Settings};
use crate::storage::{read_json, write_json};
use crate::throttle::Throttle;
use crate::urls::notification_target_url;
use chrono::{Local, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// 個別に OS 通知を出す最大件数。一度に出す分がこれを超えたら、まとめ通知にする。
/// 1 分間に個別に出す数の上限も兼ねる。
pub const MAX_INDIVIDUAL_NOTIFICATIONS: usize = 2;

const STATE_FILE: &str = "state.json";
const FULL_CHECK_COUNT: u8 = 100;
/// ほかの端末で既読にしたお知らせは最新の id に表れないので、この間隔では必ず一覧ごと取得する。
const FULL_CHECK_INTERVAL: Duration = Duration::from_secs(60);
/// 確認に失敗した後の最短の間隔。Backlog は、レート制限を受けたら 1 分待つよう案内している。
const RETRY_INTERVAL_SECS: u64 = 60;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    #[serde(default)]
    pub dedup: DedupState,
    #[serde(default)]
    pub reminders: Reminders,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub paused_until: Option<i64>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PollStatusKind {
    Idle,
    Polling,
    Paused,
    MissingKey,
    AuthError,
    NetworkError,
    RateLimited,
    Ok,
    Error,
}

impl PollStatusKind {
    pub fn tray_label(self) -> &'static str {
        match self {
            Self::Idle => "待機中",
            Self::Polling => "確認中",
            Self::Paused => "一時停止中",
            Self::MissingKey => "APIキー未設定",
            Self::AuthError => "認証エラー",
            Self::NetworkError => "ネットワークエラー",
            Self::RateLimited => "レート制限",
            Self::Ok => "自動確認はオン",
            Self::Error => "エラー",
        }
    }

    pub fn is_failure(self) -> bool {
        match self {
            Self::MissingKey
            | Self::AuthError
            | Self::NetworkError
            | Self::RateLimited
            | Self::Error => true,
            Self::Idle | Self::Polling | Self::Paused | Self::Ok => false,
        }
    }

    /// この状態で終わった確認から、次の自動確認までの秒数。
    pub fn next_check_secs(self, interval: u64) -> u64 {
        if self.is_failure() {
            interval.max(RETRY_INTERVAL_SECS)
        } else {
            interval
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub kind: PollStatusKind,
    pub message: String,
    pub paused: bool,
    pub paused_until: Option<String>,
    pub last_checked_at: Option<String>,
    pub tray_label: String,
    pub unread_count: usize,
}

impl Default for AppStatus {
    fn default() -> Self {
        Self {
            kind: PollStatusKind::Idle,
            message: "待機中".into(),
            paused: false,
            paused_until: None,
            last_checked_at: None,
            tray_label: PollStatusKind::Idle.tray_label().into(),
            unread_count: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PollOutcome {
    pub unread: Vec<Notification>,
    /// 取得した範囲にあった既読の id。範囲より古いお知らせは、既読かどうか分からない。
    pub read_ids: HashSet<u64>,
    pub new_notifications: Vec<Notification>,
    pub baseline_recorded: bool,
    pub full_check: FullCheck,
}

/// 最後に一覧ごと取得したときの記録。
#[derive(Debug, Clone, Copy)]
pub struct FullCheck {
    newest_id: Option<u64>,
    at: Instant,
}

pub fn load_persisted_state(dir: &Path) -> PersistedState {
    read_json(dir, STATE_FILE)
}

pub fn save_persisted_state(dir: &Path, state: &PersistedState) -> Result<(), String> {
    write_json(dir, STATE_FILE, state)
}

pub fn is_snooze_expired(paused_until: Option<i64>, now_ts: i64) -> bool {
    matches!(paused_until, Some(until) if now_ts >= until)
}

pub fn format_paused_until(ts: i64) -> Option<String> {
    let dt = Utc.timestamp_opt(ts, 0).single()?;
    let local = dt.with_timezone(&Local);
    let now = Local::now();
    if local.date_naive() == now.date_naive() {
        Some(local.format("%H:%M").to_string())
    } else {
        Some(local.format("%m/%d %H:%M").to_string())
    }
}

pub fn paused_message(paused_until: Option<i64>) -> String {
    match paused_until.and_then(format_paused_until) {
        Some(label) => format!("自動確認を一時停止しています（{label} に再開）"),
        None => "自動確認を一時停止しています".into(),
    }
}

pub fn paused_tray_label(paused_until: Option<i64>) -> String {
    match paused_until.and_then(format_paused_until) {
        Some(label) => format!("一時停止中（{label} まで）"),
        None => "一時停止中".into(),
    }
}

pub fn status_from_error(error: &ApiError, paused: bool, paused_until: Option<i64>, unread_count: usize) -> AppStatus {
    AppStatus {
        kind: error.kind(),
        message: error.to_string(),
        paused,
        paused_until: paused_until.and_then(format_paused_until),
        last_checked_at: Some(now_label()),
        tray_label: if paused {
            paused_tray_label(paused_until)
        } else {
            error.kind().tray_label().into()
        },
        unread_count,
    }
}

pub fn now_label() -> String {
    Local::now().format("%m/%d %H:%M").to_string()
}

fn to_item(host: &str, item: &Notification) -> NotificationItem {
    NotificationItem {
        id: item.id,
        already_read: item.already_read,
        reason: item.reason,
        reason_label: reason_label(item.reason).to_string(),
        summary: item.summary_text(),
        key: item.key(),
        url: notification_target_url(host, item).unwrap_or_else(|_| format!("https://{host}/")),
        created: item.created.clone(),
        sender_name: item.sender.as_ref().and_then(|sender| sender.name.clone()),
        body: item.comment_text().map(str::to_owned),
    }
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
        .fetch_notifications(&settings.host, &settings.api_key, FULL_CHECK_COUNT)
        .await?;
    let full_check = FullCheck {
        newest_id: fetched.first().map(|item| item.id),
        at: Instant::now(),
    };
    let read_ids = fetched.iter().filter(|item| item.already_read).map(|item| item.id).collect();
    let unread = unread_only(fetched);
    let DedupResult {
        baseline_recorded,
        new_notifications,
    } = dedup.apply(&unread);
    Ok(PollOutcome {
        unread,
        read_ids,
        new_notifications,
        baseline_recorded,
        full_check,
    })
}

/// 最新の 1 件だけを見て、前回の一覧から増えていなければ `None` を返す。
pub async fn poll_if_changed(
    client: &BacklogClient,
    settings: &Settings,
    dedup: &mut DedupState,
    last: FullCheck,
) -> Result<Option<PollOutcome>, ApiError> {
    if last.at.elapsed() < FULL_CHECK_INTERVAL {
        let newest = client
            .fetch_notifications(&settings.host, &settings.api_key, 1)
            .await?;
        if newest.first().map(|item| item.id) == last.newest_id {
            return Ok(None);
        }
    }
    poll_once(client, settings, dedup).await.map(Some)
}

struct OpenError {
    id: u64,
    message: String,
}

pub struct RuntimeState {
    pub settings: Settings,
    pub persisted: PersistedState,
    pub status: AppStatus,
    pub recent: Vec<NotificationItem>,
    pub full_check: Option<FullCheck>,
    throttle: Throttle,
    /// このアプリで既読にした id。進行中の確認は、これらをまだ未読として返すことがある。
    /// Backlog では未読に戻せないので、スペースが変わるまで持ち続けてよい。
    read_ids: HashSet<u64>,
    open_error: Option<OpenError>,
    /// 最後にログへ書いた確認の結果。失敗ならその種類。
    logged_check: Option<Result<(), String>>,
    pub client: BacklogClient,
    pub data_dir: std::path::PathBuf,
}

impl RuntimeState {
    pub fn new(data_dir: std::path::PathBuf) -> Result<Self, ApiError> {
        let settings = load_settings(&data_dir);
        let mut persisted = load_persisted_state(&data_dir);
        if persisted.paused && is_snooze_expired(persisted.paused_until, Utc::now().timestamp()) {
            persisted.paused = false;
            persisted.paused_until = None;
            log::info!("一時停止の期限が過ぎたので再開");
            let _ = save_persisted_state(&data_dir, &persisted);
        }
        let client = BacklogClient::new(api_base_override())?;
        let mut status = AppStatus {
            paused: persisted.paused,
            paused_until: persisted.paused_until.and_then(format_paused_until),
            ..AppStatus::default()
        };
        if persisted.paused {
            status.kind = PollStatusKind::Paused;
            status.message = paused_message(persisted.paused_until);
            status.tray_label = paused_tray_label(persisted.paused_until);
        }
        Ok(Self {
            settings,
            persisted,
            status,
            recent: Vec::new(),
            full_check: None,
            throttle: Throttle::default(),
            read_ids: HashSet::new(),
            open_error: None,
            logged_check: None,
            client,
            data_dir,
        })
    }

    /// 設定を保存して差し替える。通知済みの記録はスペースごとのものなので、
    /// スペースが変われば捨て、次の確認で既存の未読を記録し直す。
    pub fn replace_settings(&mut self, next: Settings) -> Result<(), String> {
        save_settings(&self.data_dir, &next)?;
        if next.host != self.settings.host {
            self.persisted.dedup = DedupState::default();
            self.persisted.reminders = Reminders::default();
            self.recent.clear();
            self.full_check = None;
            self.throttle = Throttle::default();
            self.read_ids.clear();
            self.open_error = None;
            self.status.unread_count = 0;
            let _ = save_persisted_state(&self.data_dir, &self.persisted);
        }
        self.settings = next;
        Ok(())
    }

    pub fn set_notify_assigned(&mut self, on: bool, now: i64) -> Result<(), String> {
        self.replace_settings(Settings {
            assigned_notice: self.settings.assigned_notice.switched(on, now),
            ..self.settings.clone()
        })
    }

    /// 確認は短い間隔で走るので、結果が前回から変わったときだけログに書く。
    pub fn log_check(&mut self, result: Result<(), &ApiError>) {
        let result = result.map_err(ApiError::log_label);
        if self.logged_check.as_ref() == Some(&result) {
            return;
        }
        match &result {
            Ok(()) => log::info!("確認に成功"),
            Err(label) => log::warn!("確認に失敗: {label}"),
        }
        self.logged_check = Some(result);
    }

    pub fn list_unread(&mut self, unread: &[Notification]) {
        self.recent = unread
            .iter()
            .filter(|item| !self.read_ids.contains(&item.id))
            .map(|item| to_item(&self.settings.host, item))
            .collect();
    }

    /// 新着のうち、今 OS 通知を出すものを返す。`list_unread` の後に呼ぶ。
    pub fn due_notifications(&mut self, new_notifications: Vec<Notification>) -> Vec<Notification> {
        let recent = &self.recent;
        let assigned_notice = self.settings.assigned_notice;
        self.throttle.admit(new_notifications, Instant::now(), |new| {
            assigned_notice.allows(new) && recent.iter().any(|item| item.id == new.id)
        })
    }

    /// `host` は既読にしたお知らせのスペース。id はスペースごとのものなので、
    /// 応答を待つ間にスペースが変わっていれば何もしない。
    pub fn mark_read(&mut self, host: &str, id: u64) {
        if host != self.settings.host {
            return;
        }
        self.read_ids.insert(id);
        self.recent.retain(|item| item.id != id);
        self.status.unread_count = self.recent.len();
        self.cancel_reminder(id);
    }

    /// 一覧にあるお知らせの再通知を予約し、その時刻を返す。
    pub fn remind_later(&mut self, id: u64, when: RemindWhen) -> Result<i64, String> {
        let item = self
            .recent
            .iter()
            .find(|item| item.id == id)
            .ok_or("このお知らせは、もう未読一覧にありません")?;
        let at = when.timestamp(&Local::now());
        let mut next = self.persisted.clone();
        next.reminders.set(Reminder {
            id,
            at,
            notification: item_notification(&self.settings.host, item.clone()),
        });
        save_persisted_state(&self.data_dir, &next)?;
        self.persisted = next;
        Ok(at)
    }

    pub fn cancel_reminder(&mut self, id: u64) {
        if self.persisted.reminders.cancel(id) {
            let _ = save_persisted_state(&self.data_dir, &self.persisted);
        }
    }

    /// 一覧ごと取得した結果で予約を見直し、今出す再通知を返す。一時停止中は、再開するまで残す。
    /// 返した予約は残らないので、続けて `persisted` を保存する。
    pub fn due_reminders(&mut self, read_ids: &HashSet<u64>, now: i64) -> Vec<Reminder> {
        self.persisted.reminders.cancel_read(read_ids);
        if self.persisted.paused {
            return Vec::new();
        }
        self.persisted.reminders.take_due(now)
    }

    pub fn clear_open_error(&mut self) {
        self.open_error = None;
    }

    pub fn fail_open(&mut self, host: &str, id: u64, message: String) {
        if host == self.settings.host {
            self.open_error = Some(OpenError { id, message });
        }
    }

    /// 最後に開いたお知らせの失敗。ほかの端末で既読にするなどして一覧から消えたら、もう見せない。
    pub fn open_error(&self) -> Option<&str> {
        self.open_error
            .as_ref()
            .filter(|error| self.recent.iter().any(|item| item.id == error.id))
            .map(|error| error.message.as_str())
    }
}

pub type SharedState = Arc<Mutex<RuntimeState>>;

fn notification_title(item: &NotificationItem) -> String {
    match &item.key {
        Some(key) => format!("Backlog: {key}（{}）", item.reason_label),
        None => format!("Backlog {}", item.reason_label),
    }
}

fn notification_body(item: &NotificationItem) -> String {
    let summary = &item.summary;
    let sender = item.sender_name.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let comment = item
        .body
        .as_deref()
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(80).collect::<String>());

    match (sender, comment) {
        (Some(name), Some(text)) => format!("{summary}\n{name}: {text}"),
        (Some(name), None) => format!("{summary}\n{name}"),
        (None, Some(text)) => format!("{summary}\n{text}"),
        (None, None) => summary.clone(),
    }
}

/// お知らせ 1 件の通知。
fn item_notification(host: &str, item: NotificationItem) -> OsNotification {
    OsNotification {
        title: notification_title(&item),
        body: notification_body(&item),
        target: ClickTarget::Item {
            host: host.to_owned(),
            item: Box::new(NotificationItem { body: None, ..item }),
        },
    }
}

/// OS 通知をクリックしたときに開くもの。通知に付けて OS に預けるので、
/// 一覧から消えた後やアプリを再起動した後のクリックでも読み戻せる。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ClickTarget {
    /// `host` はお知らせのスペース。クリックするまでに接続先が変わっていることがある。
    /// `item` の本文は開くのに使わず、長いことがあるので OS に預けない。
    Item {
        host: String,
        item: Box<NotificationItem>,
    },
    Inbox,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OsNotification {
    pub title: String,
    pub body: String,
    pub target: ClickTarget,
}

/// 新着件数に応じて OS 通知を組み立てる。
/// 3 件以上同時に届いた場合は、通知の連打を防ぐため 1 通のまとめ通知にする。
pub fn build_os_notifications(
    host: &str,
    new_notifications: &[Notification],
) -> Vec<OsNotification> {
    if new_notifications.is_empty() {
        return Vec::new();
    }
    if new_notifications.len() <= MAX_INDIVIDUAL_NOTIFICATIONS {
        return new_notifications
            .iter()
            .map(|item| item_notification(host, to_item(host, item)))
            .collect();
    }
    let first = &new_notifications[0];
    let rest = new_notifications.len() - 1;
    // 一覧は最新 100 件までしか取得しないので、それより多いかは分からない。
    let or_more = if new_notifications.len() >= FULL_CHECK_COUNT.into() { "以上" } else { "" };
    let title = format!("Backlog: 新着お知らせ {} 件{or_more}", new_notifications.len());
    let first_line = match first.key() {
        Some(key) => format!("{key} {}", first.summary_text()),
        None => first.summary_text(),
    };
    let body = format!("{first_line}\nほか {rest} 件{or_more}の新着があります");
    vec![OsNotification {
        title,
        body,
        target: ClickTarget::Inbox,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backlog::{
        parse_notifications, Comment, Issue, Project, PullRequest, Repository, Sender,
    };

    #[test]
    fn poll_status_kind_matches_typescript_union() {
        let source = include_str!("../../src/types.ts");
        let union = source
            .split_once("export type PollStatusKind =")
            .and_then(|(_, rest)| rest.split_once(';'))
            .expect("src/types.ts の PollStatusKind")
            .0;
        let ts_kinds: HashSet<String> =
            union.split('"').skip(1).step_by(2).map(str::to_owned).collect();
        let rust_kinds: HashSet<String> = [
            PollStatusKind::Idle,
            PollStatusKind::Polling,
            PollStatusKind::Paused,
            PollStatusKind::MissingKey,
            PollStatusKind::AuthError,
            PollStatusKind::NetworkError,
            PollStatusKind::RateLimited,
            PollStatusKind::Ok,
            PollStatusKind::Error,
        ]
        .into_iter()
        .map(|kind| serde_json::from_value(serde_json::to_value(kind).unwrap()).unwrap())
        .collect();
        assert_eq!(rust_kinds, ts_kinds);
    }

    fn sample_notification(id: u64, key: &str, sender: Option<&str>, comment: Option<&str>) -> Notification {
        Notification {
            id,
            already_read: false,
            reason: 2,
            project: None,
            issue: Some(Issue {
                issue_key: key.to_string(),
                summary: Some(format!("件名-{id}")),
            }),
            comment: comment.map(|c| Comment {
                id: Some(id * 10),
                content: Some(c.to_string()),
            }),
            repository: None,
            pull_request: None,
            pull_request_comment: None,
            sender: sender.map(|name| Sender {
                name: Some(name.to_string()),
                user_id: None,
            }),
            created: None,
        }
    }

    #[test]
    fn formats_individual_notification_with_sender_and_comment() {
        let item = sample_notification(1, "PROJ-1", Some("田中"), Some("確認しました"));
        let built = build_os_notifications("a.backlog.jp", &[item]);
        assert_eq!(built[0].title, "Backlog: PROJ-1（コメント）");
        assert_eq!(built[0].body, "件名-1\n田中: 確認しました");
    }

    #[test]
    fn pull_request_is_listed_and_notified_by_its_number_and_title() {
        let items = parse_notifications(
            r#"[{
                "id": 21, "alreadyRead": false, "reason": 11,
                "project": { "projectKey": "PROJ" },
                "issue": null, "comment": null,
                "repository": { "name": "sample-app" },
                "pullRequest": {
                    "number": 8, "summary": "課題付きの PR",
                    "issue": { "issueKey": "PROJ-9", "summary": "PR に付いた課題" }
                },
                "sender": { "name": "sender-c" }
            }]"#,
        )
        .unwrap();
        let built = build_os_notifications("a.backlog.jp", &items);
        assert_eq!(built[0].title, "Backlog: PR #8（PRにコメント）");
        assert_eq!(built[0].body, "課題付きの PR\nsender-c");

        let dir = tempfile::tempdir().unwrap();
        let mut runtime = runtime_on(dir.path(), "a.backlog.jp");
        runtime.list_unread(&items);
        let listed = &runtime.recent[0];
        assert_eq!(listed.key.as_deref(), Some("PR #8"));
        assert_eq!(listed.summary, "課題付きの PR");
        assert_eq!(listed.url, "https://a.backlog.jp/git/PROJ/sample-app/pullRequests/8");
    }

    #[test]
    fn listed_body_keeps_the_whole_comment() {
        let long = format!("1 行目\n{}\n最後の行", "あ".repeat(5000));
        let item = sample_notification(1, "PROJ-1", None, Some(&long));
        assert_eq!(to_item("a.backlog.jp", &item).body, Some(long));
    }

    #[test]
    fn pull_request_comment_is_listed_as_body() {
        let items = parse_notifications(
            r#"[{
                "id": 21, "alreadyRead": false, "reason": 11,
                "comment": null,
                "pullRequest": { "number": 8, "summary": "PR の件名" },
                "pullRequestComment": { "id": 210, "content": "レビューしました" }
            }]"#,
        )
        .unwrap();
        let listed = to_item("a.backlog.jp", &items[0]);
        assert_eq!(listed.body.as_deref(), Some("レビューしました"));
    }

    #[test]
    fn pull_request_wins_over_top_level_issue() {
        let mut item = sample_notification(1, "PROJ-9", None, None);
        item.project = Some(Project {
            project_key: "PROJ".into(),
        });
        item.repository = Some(Repository {
            name: "sample-app".into(),
        });
        item.pull_request = Some(PullRequest {
            number: 8,
            summary: Some("PR の件名".into()),
        });
        let listed = to_item("a.backlog.jp", &item);
        assert_eq!(listed.summary, "PR の件名");
        assert_eq!(listed.url, "https://a.backlog.jp/git/PROJ/sample-app/pullRequests/8");
    }

    #[test]
    fn batches_three_or_more_notifications_into_one_summary() {
        let items = vec![
            sample_notification(1, "PROJ-1", Some("田中"), Some("コメント1")),
            sample_notification(2, "PROJ-2", Some("佐藤"), None),
            sample_notification(3, "PROJ-3", None, None),
        ];
        let built = build_os_notifications("a.backlog.jp", &items);
        assert_eq!(built.len(), 1);
        assert_eq!(built[0].title, "Backlog: 新着お知らせ 3 件");
        assert!(built[0].body.contains("PROJ-1 件名-1"));
        assert!(built[0].body.contains("ほか 2 件の新着があります"));
        assert_eq!(built[0].target, ClickTarget::Inbox);
    }

    #[test]
    fn individual_notification_opens_the_same_item_as_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let mut runtime = runtime_on(dir.path(), "a.backlog.jp");
        let items = [
            sample_notification(1, "PROJ-1", Some("田中"), Some("コメント1")),
            sample_notification(2, "PROJ-2", None, None),
        ];
        runtime.list_unread(&items);

        let targets: Vec<ClickTarget> = build_os_notifications("a.backlog.jp", &items)
            .iter()
            .map(|built| serde_json::to_string(&built.target).unwrap())
            .map(|stored| serde_json::from_str(&stored).unwrap())
            .collect();
        let listed: Vec<ClickTarget> = runtime
            .recent
            .iter()
            .map(|item| ClickTarget::Item {
                host: "a.backlog.jp".into(),
                item: Box::new(NotificationItem {
                    body: None,
                    ..item.clone()
                }),
            })
            .collect();
        assert_eq!(targets, listed);
    }

    /// a.backlog.jp で id 1 を確認済みにし、`next_host` で保存して再起動したあと、
    /// 未読 1, 2 のうち通知される id を返す。
    fn notified_after_saving_host(next_host: &str) -> Vec<u64> {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings {
            host: "a.backlog.jp".into(),
            ..Settings::default()
        };
        save_settings(dir.path(), &settings).unwrap();
        let mut runtime = RuntimeState::new(dir.path().to_path_buf()).unwrap();
        let first = sample_notification(1, "PROJ-1", None, None);
        let second = sample_notification(2, "PROJ-2", None, None);
        runtime.persisted.dedup.apply(std::slice::from_ref(&first));
        save_persisted_state(dir.path(), &runtime.persisted).unwrap();

        runtime
            .replace_settings(Settings {
                host: next_host.into(),
                ..settings
            })
            .unwrap();

        let mut restarted = RuntimeState::new(dir.path().to_path_buf()).unwrap();
        assert_eq!(restarted.settings.host, next_host);
        let result = restarted.persisted.dedup.apply(&[first, second]);
        result.new_notifications.iter().map(|item| item.id).collect()
    }

    #[test]
    fn switching_space_does_not_notify_its_existing_unread() {
        assert!(notified_after_saving_host("b.backlog.jp").is_empty());
    }

    #[test]
    fn saving_same_space_still_notifies_new_unread() {
        assert_eq!(notified_after_saving_host("a.backlog.jp"), vec![2]);
    }

    fn runtime_on(dir: &Path, host: &str) -> RuntimeState {
        let settings = Settings {
            host: host.into(),
            ..Settings::default()
        };
        save_settings(dir, &settings).unwrap();
        RuntimeState::new(dir.to_path_buf()).unwrap()
    }

    /// id と作成時刻が同じ値の、担当者になったお知らせ。
    fn assigned(id: u64, comment: Option<&str>) -> Notification {
        Notification {
            reason: 1,
            created: Some(Utc.timestamp_opt(id as i64, 0).unwrap().to_rfc3339()),
            ..sample_notification(id, "PROJ-1", None, comment)
        }
    }

    /// `arrived` が新着として届いたときに通知する id。
    fn notified_ids(runtime: &mut RuntimeState, arrived: &[Notification]) -> Vec<u64> {
        runtime.throttle = Throttle::default();
        runtime.list_unread(arrived);
        runtime.due_notifications(arrived.to_vec()).iter().map(|item| item.id).collect()
    }

    #[test]
    fn plain_assignment_is_listed_but_not_notified_while_off() {
        let dir = tempfile::tempdir().unwrap();
        let mut runtime = runtime_on(dir.path(), "a.backlog.jp");
        let arrived = [
            assigned(1, None),
            assigned(2, Some("お願いします")),
            sample_notification(3, "PROJ-3", None, None),
        ];
        assert_eq!(notified_ids(&mut runtime, &arrived), [1, 2, 3]);

        runtime.set_notify_assigned(false, 10).unwrap();
        let mut restarted = RuntimeState::new(dir.path().to_path_buf()).unwrap();
        assert_eq!(notified_ids(&mut restarted, &arrived), [2, 3]);
        assert_eq!(listed_ids(&restarted), [1, 2, 3]);
    }

    #[test]
    fn assignment_made_while_off_is_not_notified_after_turning_on() {
        let dir = tempfile::tempdir().unwrap();
        let mut runtime = runtime_on(dir.path(), "a.backlog.jp");
        runtime.set_notify_assigned(false, 10).unwrap();
        runtime.set_notify_assigned(true, 20).unwrap();
        assert_eq!(notified_ids(&mut runtime, &[assigned(19, None), assigned(20, None)]), [20]);
    }

    fn listed_ids(runtime: &RuntimeState) -> Vec<u64> {
        runtime.recent.iter().map(|item| item.id).collect()
    }

    #[test]
    fn stale_response_does_not_bring_back_read_notification() {
        let dir = tempfile::tempdir().unwrap();
        let mut runtime = runtime_on(dir.path(), "a.backlog.jp");
        let response = [
            sample_notification(1, "PROJ-1", None, None),
            sample_notification(2, "PROJ-2", None, None),
            sample_notification(3, "PROJ-3", None, None),
        ];
        runtime.list_unread(&response);

        runtime.mark_read("a.backlog.jp", 2);
        assert_eq!(listed_ids(&runtime), vec![1, 3]);
        assert_eq!(runtime.status.unread_count, 2);

        runtime.list_unread(&response);
        assert_eq!(listed_ids(&runtime), vec![1, 3]);
    }

    #[test]
    fn open_error_is_shown_only_while_its_notification_is_unread() {
        let dir = tempfile::tempdir().unwrap();
        let mut runtime = runtime_on(dir.path(), "a.backlog.jp");
        let first = sample_notification(1, "PROJ-1", None, None);
        let second = sample_notification(2, "PROJ-2", None, None);
        runtime.list_unread(&[first, second.clone()]);

        runtime.fail_open("a.backlog.jp", 1, "失敗".into());
        assert_eq!(runtime.open_error(), Some("失敗"));

        runtime.list_unread(&[second]);
        assert_eq!(runtime.open_error(), None);
    }

    #[test]
    fn marking_read_in_previous_space_keeps_same_id_in_new_space() {
        let dir = tempfile::tempdir().unwrap();
        let mut runtime = runtime_on(dir.path(), "a.backlog.jp");
        let next = Settings {
            host: "b.backlog.jp".into(),
            ..runtime.settings.clone()
        };
        runtime.mark_read("a.backlog.jp", 1);
        runtime.replace_settings(next).unwrap();
        runtime.mark_read("a.backlog.jp", 2);

        runtime.list_unread(&[
            sample_notification(1, "OTHER-1", None, None),
            sample_notification(2, "OTHER-2", None, None),
        ]);
        assert_eq!(listed_ids(&runtime), vec![1, 2]);
    }

    fn reminded_ids(runtime: &mut RuntimeState, read_ids: &[u64], now: i64) -> Vec<u64> {
        runtime
            .due_reminders(&read_ids.iter().copied().collect(), now)
            .iter()
            .map(|reminder| reminder.id)
            .collect()
    }

    /// 未読 1, 2 を一覧に出し、どちらも 1 時間後に予約する。
    fn runtime_with_reminders(dir: &Path) -> (RuntimeState, i64) {
        let mut runtime = runtime_on(dir, "a.backlog.jp");
        runtime.list_unread(&[
            sample_notification(1, "PROJ-1", Some("田中"), Some("確認しました")),
            sample_notification(2, "PROJ-2", None, None),
        ]);
        runtime.remind_later(1, RemindWhen::InOneHour).unwrap();
        let at = runtime.remind_later(2, RemindWhen::InOneHour).unwrap();
        (runtime, at)
    }

    #[test]
    fn reminder_after_restart_is_the_same_as_the_first_notification() {
        let dir = tempfile::tempdir().unwrap();
        let (_, at) = runtime_with_reminders(dir.path());
        let mut restarted = RuntimeState::new(dir.path().to_path_buf()).unwrap();
        let reminders = restarted.due_reminders(&HashSet::new(), at);
        let first = sample_notification(1, "PROJ-1", Some("田中"), Some("確認しました"));
        assert_eq!(reminders[0].notification, build_os_notifications("a.backlog.jp", &[first])[0]);
    }

    #[test]
    fn read_notification_is_not_reminded() {
        let dir = tempfile::tempdir().unwrap();
        let (mut runtime, at) = runtime_with_reminders(dir.path());
        runtime.mark_read("a.backlog.jp", 1);
        assert!(reminded_ids(&mut runtime, &[2], at).is_empty());

        let mut restarted = RuntimeState::new(dir.path().to_path_buf()).unwrap();
        assert_eq!(reminded_ids(&mut restarted, &[], at), [2], "アプリで既読にした予約は保存からも消える");
    }

    #[test]
    fn reminder_waits_until_polling_resumes() {
        let dir = tempfile::tempdir().unwrap();
        let (mut runtime, at) = runtime_with_reminders(dir.path());
        runtime.persisted.paused = true;
        assert!(reminded_ids(&mut runtime, &[], at).is_empty());
        runtime.persisted.paused = false;
        assert_eq!(reminded_ids(&mut runtime, &[], at), [1, 2]);
    }

    #[test]
    fn switching_space_discards_reminders() {
        let dir = tempfile::tempdir().unwrap();
        let (mut runtime, at) = runtime_with_reminders(dir.path());
        let next = Settings {
            host: "b.backlog.jp".into(),
            ..runtime.settings.clone()
        };
        runtime.replace_settings(next).unwrap();
        assert!(reminded_ids(&mut runtime, &[], at).is_empty());
    }

    #[test]
    fn snooze_expiration_checks_timestamp() {
        assert!(!is_snooze_expired(None, 1000));
        assert!(!is_snooze_expired(Some(1001), 1000));
        assert!(is_snooze_expired(Some(1000), 1000));
        assert!(is_snooze_expired(Some(999), 1000));
    }
}
