mod backlog;
mod dedup;
mod error;
mod keychain;
mod logging;
#[cfg_attr(target_os = "macos", path = "os_notification/macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "os_notification/plugin.rs")]
mod os_notification;
mod poller;
mod reminder;
mod settings;
mod storage;
mod throttle;
mod updater;
mod urls;

use crate::backlog::{BacklogClient, Notification, NotificationItem};
use crate::error::{ApiError, ConnectionTestResult};
use crate::poller::{
    build_os_notifications, format_paused_until, is_snooze_expired, now_label, paused_message,
    paused_tray_label, poll_if_changed, poll_once, save_persisted_state, status_from_error, AppStatus, ClickTarget,
    OsNotification, PollStatusKind, RuntimeState, SharedState,
};
use crate::reminder::RemindWhen;
use crate::settings::{
    data_dir, resolve_api_key, save_settings as persist_settings, validate_poll_interval,
    Appearance, PublicSettings, Settings,
};
use crate::urls::{api_key_settings_url, is_in_space, normalize_host};
use chrono::Utc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{IconMenuItem, Menu, MenuBuilder, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::{Mutex, Notify};

const MAX_TRAY_NOTIFICATIONS: usize = 5;
const MAX_TRAY_ITEM_CHARS: usize = 42;
const MAX_TRAY_ERROR_CHARS: usize = 60;
const MAX_ERROR_SUBJECT_CHARS: usize = 20;

struct PollControl {
    wake: Notify,
    poll_immediately: AtomicBool,
    /// 確認を一度に 1 つだけ進める。重なると同じお知らせを二度通知する。
    running: Mutex<()>,
    /// 今メニューバーに出ている内容。
    /// 状態の読み取りからメニューの差し替えまでロックを持つ。重なると古いメニューが後から残る。
    tray: Mutex<Option<TrayView>>,
}

#[derive(PartialEq)]
struct TrayView {
    paused: bool,
    label: String,
    recent: Vec<NotificationItem>,
    open_error: Option<String>,
}

fn load_png_icon(bytes: &[u8]) -> tauri::Result<Image<'static>> {
    Image::from_bytes(bytes)
}

fn templated_icon_item(
    app: &AppHandle,
    id: &str,
    text: &str,
    icon_bytes: &[u8],
    accelerator: Option<&str>,
) -> tauri::Result<IconMenuItem<tauri::Wry>> {
    let icon = load_png_icon(icon_bytes)?;
    let item = IconMenuItem::with_id(app, id, text, true, Some(icon.clone()), accelerator)?;
    item.set_icon_templated(Some(icon))?;
    Ok(item)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}

fn format_tray_notification_label(item: &NotificationItem) -> String {
    let label = match &item.key {
        Some(key) => format!("{key} {}", item.summary),
        None => item.summary.clone(),
    };
    truncate_chars(&label, MAX_TRAY_ITEM_CHARS)
}

fn build_tray_menu(
    app: &AppHandle,
    paused: bool,
    tray_label: &str,
    recent: &[NotificationItem],
    open_error: Option<&str>,
) -> tauri::Result<Menu<tauri::Wry>> {
    let app_label = MenuItem::with_id(app, "app-label", "Backbell", false, None::<&str>)?;
    let mut builder = MenuBuilder::new(app).item(&app_label).separator();

    for item in recent.iter().take(MAX_TRAY_NOTIFICATIONS) {
        let label = format_tray_notification_label(item);
        let menu_item = MenuItem::with_id(
            app,
            format!("notif-{}", item.id),
            label,
            true,
            None::<&str>,
        )?;
        builder = builder.item(&menu_item);
    }
    if let Some(error) = open_error {
        let text = truncate_chars(error, MAX_TRAY_ERROR_CHARS);
        let error_i = MenuItem::with_id(app, "open-error", text, false, None::<&str>)?;
        builder = builder.item(&error_i);
    }
    if !recent.is_empty() || open_error.is_some() {
        builder = builder.separator();
    }

    let open_i = templated_icon_item(
        app,
        "open-inbox",
        "お知らせを開く",
        include_bytes!("../icons/menu/inbox.png"),
        Some("CmdOrCtrl+O"),
    )?;
    let check_i = templated_icon_item(
        app,
        "check",
        "今すぐ確認",
        include_bytes!("../icons/menu/refresh.png"),
        Some("CmdOrCtrl+R"),
    )?;

    builder = builder.item(&open_i).item(&check_i);

    if paused {
        let resume_i = templated_icon_item(
            app,
            "pause",
            "自動確認を再開",
            include_bytes!("../icons/menu/play.png"),
            None,
        )?;
        builder = builder.item(&resume_i);
    } else {
        let heading = MenuItem::with_id(app, "pause-heading", "自動確認を一時停止", false, None::<&str>)?;
        let snooze_30 = MenuItem::with_id(app, "snooze-30", "30分", true, None::<&str>)?;
        let snooze_60 = MenuItem::with_id(app, "snooze-60", "1時間", true, None::<&str>)?;
        let pause_i = MenuItem::with_id(app, "pause", "再開するまで", true, None::<&str>)?;
        builder = builder
            .separator()
            .item(&heading)
            .item(&snooze_30)
            .item(&snooze_60)
            .item(&pause_i);
    }

    let status_text = if recent.is_empty() {
        tray_label.to_string()
    } else {
        format!("{tray_label}（未読 {} 件）", recent.len())
    };
    let status_i = MenuItem::with_id(app, "status", status_text, false, None::<&str>)?;
    let settings_i = templated_icon_item(
        app,
        "settings",
        "設定...",
        include_bytes!("../icons/menu/settings.png"),
        Some("CmdOrCtrl+,"),
    )?;
    let quit_i = MenuItem::with_id(app, "quit", "終了", true, Some("CmdOrCtrl+Q"))?;

    builder
        .separator()
        .item(&status_i)
        .separator()
        .item(&settings_i)
        .separator()
        .item(&quit_i)
        .build()
}

#[tauri::command]
async fn get_settings(state: tauri::State<'_, SharedState>) -> Result<PublicSettings, String> {
    let guard = state.lock().await;
    Ok(guard.settings.public_view())
}

#[tauri::command]
async fn set_host(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
    control: tauri::State<'_, Arc<PollControl>>,
    host: String,
) -> Result<PublicSettings, String> {
    let host = normalize_host(&host).map_err(|err| err.to_string())?;
    let saved = {
        // 進行中の確認は、終わるときに前のスペースの通知済みの記録を書き戻す。
        let _running = control.running.lock().await;
        let mut guard = state.lock().await;
        let next = Settings {
            host,
            ..guard.settings.clone()
        };
        guard.replace_settings(next)?;
        guard.settings.public_view()
    };
    spawn_manual_check(&app);
    Ok(saved)
}

#[tauri::command]
async fn set_api_key(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
    api_key: String,
) -> Result<PublicSettings, String> {
    let dir = state.lock().await.data_dir.clone();
    let key = api_key.clone();
    tauri::async_runtime::spawn_blocking(move || keychain::save_api_key(&dir, &key))
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
    let saved = {
        let mut guard = state.lock().await;
        guard.settings.api_key = api_key;
        guard.settings.public_view()
    };
    spawn_manual_check(&app);
    Ok(saved)
}

#[tauri::command]
async fn set_poll_interval(
    state: tauri::State<'_, SharedState>,
    control: tauri::State<'_, Arc<PollControl>>,
    secs: u64,
) -> Result<PublicSettings, String> {
    validate_poll_interval(secs)?;
    let mut guard = state.lock().await;
    let next = Settings {
        poll_interval_secs: secs,
        ..guard.settings.clone()
    };
    guard.replace_settings(next)?;
    control.wake.notify_one();
    Ok(guard.settings.public_view())
}

#[tauri::command]
async fn set_notify_assigned(state: tauri::State<'_, SharedState>, enabled: bool) -> Result<(), String> {
    state.lock().await.set_notify_assigned(enabled, Utc::now().timestamp())
}

#[tauri::command]
async fn get_appearance(state: tauri::State<'_, SharedState>) -> Result<Appearance, String> {
    Ok(state.lock().await.settings.appearance)
}

/// 画面の配色は CSS がウィンドウのテーマに合わせるので、ここではアプリのテーマだけを変える。
#[tauri::command]
async fn set_appearance(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
    appearance: Appearance,
) -> Result<(), String> {
    let mut guard = state.lock().await;
    let next = Settings {
        appearance,
        ..guard.settings.clone()
    };
    persist_settings(&guard.data_dir, &next)?;
    guard.settings = next;
    app.set_theme(appearance.theme());
    Ok(())
}

#[tauri::command]
async fn get_status(state: tauri::State<'_, SharedState>) -> Result<AppStatus, String> {
    let guard = state.lock().await;
    Ok(guard.status.clone())
}

#[tauri::command]
async fn get_recent_notifications(
    state: tauri::State<'_, SharedState>,
) -> Result<Vec<NotificationItem>, String> {
    let guard = state.lock().await;
    Ok(guard.recent.clone())
}

#[tauri::command]
async fn get_open_error(state: tauri::State<'_, SharedState>) -> Result<Option<String>, String> {
    Ok(state.lock().await.open_error().map(str::to_owned))
}

#[tauri::command]
async fn test_connection(
    state: tauri::State<'_, SharedState>,
    host: String,
    api_key: String,
) -> Result<ConnectionTestResult, String> {
    let (client, settings) = {
        let guard = state.lock().await;
        (guard.client.clone(), guard.settings.clone())
    };
    let key = resolve_api_key(&settings.api_key, &api_key);
    let host = if host.trim().is_empty() {
        settings.host
    } else {
        host
    };
    match client.fetch_myself(&host, &key).await {
        Ok(user) => Ok(ConnectionTestResult::success(user.name, user.user_id)),
        Err(err) => Ok(ConnectionTestResult::failure(err.to_string())),
    }
}

#[tauri::command]
async fn send_test_notification(app: AppHandle) -> Result<(), String> {
    let notification = OsNotification {
        title: "Backbell のテスト通知".into(),
        body: "新しいお知らせが届くと、このように表示されます".into(),
        target: ClickTarget::Inbox,
    };
    os_notification::show(&app, &notification).await
}

#[tauri::command]
async fn open_api_key_page(app: AppHandle, host: String) -> Result<String, String> {
    let url = api_key_settings_url(&host).map_err(|err| err.to_string())?;
    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(|err| err.to_string())?;
    Ok(url)
}

/// ログイン時の自動起動にだけ付く。付いていない起動は、利用者が自分で開いたものとして扱う。
const AUTOSTART_ARG: &str = "--autostart";

/// 引数を付けずに登録された自動起動を、引数付きで登録し直す。
/// 登録は実行中のファイルを指すので、手元でビルドしたものが配布版の登録を書き換えないよう、配布版だけで行う。
fn add_autostart_arg(app: &AppHandle) {
    if cfg!(any(debug_assertions, feature = "api-base-override")) {
        return;
    }
    let manager = app.autolaunch();
    if manager.is_enabled().unwrap_or(false) {
        if let Err(err) = manager.enable() {
            log::warn!("自動起動を登録し直せません: {err}");
        }
    }
}

#[tauri::command]
fn get_autostart(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|err| err.to_string())
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let manager = app.autolaunch();
    if enabled {
        manager.enable().map_err(|err| err.to_string())?;
    } else {
        manager.disable().map_err(|err| err.to_string())?;
    }
    manager.is_enabled().map_err(|err| err.to_string())
}

#[tauri::command]
async fn check_now(app: AppHandle, state: tauri::State<'_, SharedState>) -> Result<AppStatus, String> {
    run_poll_cycle(&app, &state, true).await;
    let guard = state.lock().await;
    Ok(guard.status.clone())
}

#[tauri::command]
async fn pause_for(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
    minutes: Option<u64>,
) -> Result<AppStatus, String> {
    set_pause_state(&app, true, minutes).await;
    let guard = state.lock().await;
    Ok(guard.status.clone())
}

#[tauri::command]
async fn resume_polling(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
) -> Result<AppStatus, String> {
    set_pause_state(&app, false, None).await;
    let guard = state.lock().await;
    Ok(guard.status.clone())
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

fn error_subject(item: &NotificationItem) -> String {
    match &item.key {
        Some(key) => key.clone(),
        None => truncate_chars(&item.summary, MAX_ERROR_SUBJECT_CHARS),
    }
}

/// 既読にできなくても課題や PR は読めるように、先にブラウザで開く。
/// id はスペースごとのものなので、`host` が接続中のスペースでなければ既読化を送らない。
async fn open_and_mark_as_read(
    app: &AppHandle,
    client: &BacklogClient,
    settings: Settings,
    host: &str,
    item: &NotificationItem,
) -> Result<(), String> {
    app.opener()
        .open_url(&item.url, None::<&str>)
        .map_err(|err| format!("{} を開けませんでした: {err}", error_subject(item)))?;
    if host != settings.host {
        return Ok(());
    }
    app.state::<SharedState>().lock().await.cancel_reminder(item.id);
    mark_as_read(app, client, settings, item).await
}

/// `item` は `settings` のスペースのお知らせ。
async fn mark_as_read(
    app: &AppHandle,
    client: &BacklogClient,
    mut settings: Settings,
    item: &NotificationItem,
) -> Result<(), String> {
    // 通知のクリックで起動した直後は、まだキーを読み込んでいない。
    let marked = match ensure_api_key(&app.state::<SharedState>(), &mut settings).await {
        Ok(()) => client.mark_as_read(&settings.host, &settings.api_key, item.id).await,
        Err(err) => Err(err),
    };
    marked.map_err(|err| {
        log::warn!("既読化に失敗（ID: {}）: {}", item.id, err.log_label());
        format!("{} を既読にできませんでした: {err}", error_subject(item))
    })
}

async fn open_item(app: &AppHandle, host: &str, item: &NotificationItem) -> Result<(), String> {
    let state = app.state::<SharedState>();
    let (client, settings) = {
        let mut guard = state.lock().await;
        guard.clear_open_error();
        (guard.client.clone(), guard.settings.clone())
    };
    emit_refresh(app);
    let result = open_and_mark_as_read(app, &client, settings, host, item).await;
    {
        let mut guard = state.lock().await;
        match &result {
            Ok(()) => guard.mark_read(host, item.id),
            Err(message) => guard.fail_open(host, item.id, message.clone()),
        }
    }
    emit_refresh(app);
    update_tray(app).await;
    result
}

/// 失敗は `open_error` としてメニューに出る。
async fn open_notification_by_id(app: &AppHandle, id: u64) {
    let (host, item) = {
        let state = app.state::<SharedState>();
        let guard = state.lock().await;
        (
            guard.settings.host.clone(),
            guard.recent.iter().find(|item| item.id == id).cloned(),
        )
    };
    match item {
        Some(item) => {
            let _ = open_item(app, &host, &item).await;
        }
        // 押した直後に一覧から外れていれば開くものはなく、表示だけを合わせる。
        None => {
            emit_refresh(app);
            update_tray(app).await;
        }
    }
}

fn open_click_target(app: &AppHandle, target: ClickTarget) {
    match target {
        ClickTarget::Inbox => show_main_window(app, "inbox"),
        ClickTarget::Item { host, item } => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = open_item(&app, &host, &item).await;
            });
        }
    }
}

/// 画面が持つお知らせは、スペースを切り替える前のものかもしれない。
/// id はスペースごとのものなので、そのまま使うと別のお知らせを既読にする。
fn ensure_in_space(host: &str, item: &NotificationItem) -> Result<(), String> {
    if is_in_space(host, &item.url) {
        Ok(())
    } else {
        Err(format!("{} は接続中のスペースのお知らせではありません", error_subject(item)))
    }
}

#[tauri::command]
async fn open_notification(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
    item: NotificationItem,
) -> Result<(), String> {
    let host = state.lock().await.settings.host.clone();
    ensure_in_space(&host, &item)?;
    open_item(&app, &host, &item).await
}

#[tauri::command]
async fn mark_notification_read(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
    item: NotificationItem,
) -> Result<(), String> {
    let (client, settings) = {
        let guard = state.lock().await;
        (guard.client.clone(), guard.settings.clone())
    };
    let host = settings.host.clone();
    ensure_in_space(&host, &item)?;
    mark_as_read(&app, &client, settings, &item).await?;
    state.lock().await.mark_read(&host, item.id);
    emit_refresh(&app);
    update_tray(&app).await;
    Ok(())
}

#[derive(serde::Serialize)]
struct ReminderTime {
    id: u64,
    at: i64,
}

#[tauri::command]
async fn get_reminders(state: tauri::State<'_, SharedState>) -> Result<Vec<ReminderTime>, String> {
    let guard = state.lock().await;
    Ok(guard
        .persisted
        .reminders
        .iter()
        .map(|reminder| ReminderTime { id: reminder.id, at: reminder.at })
        .collect())
}

#[tauri::command]
async fn remind_later(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
    control: tauri::State<'_, Arc<PollControl>>,
    id: u64,
    when: RemindWhen,
) -> Result<i64, String> {
    let at = state.lock().await.remind_later(id, when)?;
    // 次の再通知の時刻を、待っているループに読み直させる。
    control.wake.notify_one();
    emit_refresh(&app);
    Ok(at)
}

#[tauri::command]
async fn cancel_reminder(app: AppHandle, state: tauri::State<'_, SharedState>, id: u64) -> Result<(), String> {
    state.lock().await.cancel_reminder(id);
    emit_refresh(&app);
    Ok(())
}

/// 本文は他人が書いたものなので、Web ページのほかは開かない。
#[tauri::command]
fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("開けるのは http と https の URL だけです".into());
    }
    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(|err| format!("リンクを開けませんでした: {err}"))
}

fn emit_refresh(app: &AppHandle) {
    let _ = app.emit("status-changed", ());
}

async fn update_tray(app: &AppHandle) {
    let Some(state) = app.try_state::<SharedState>() else {
        return;
    };
    let control = app.state::<Arc<PollControl>>();
    let mut shown = control.tray.lock().await;
    let view = {
        let guard = state.lock().await;
        TrayView {
            paused: guard.persisted.paused,
            label: guard.status.tray_label.clone(),
            recent: guard.recent.clone(),
            open_error: guard.open_error().map(str::to_owned),
        }
    };
    if shown.as_ref() == Some(&view) {
        return;
    }
    let tray_label = &view.label;
    let unread_count = view.recent.len();
    let tooltip = if unread_count > 0 {
        format!("Backbell: {tray_label}（未読 {unread_count} 件）")
    } else {
        format!("Backbell: {tray_label}")
    };
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(&tooltip));
        #[cfg(target_os = "macos")]
        {
            let title = if unread_count > 0 {
                unread_count.to_string()
            } else {
                String::new()
            };
            let _ = tray.set_title(Some(&title));
        }
        if let Ok(menu) =
            build_tray_menu(app, view.paused, tray_label, &view.recent, view.open_error.as_deref())
        {
            if tray.set_menu(Some(menu)).is_ok() {
                *shown = Some(view);
            }
        }
    }
}

/// WebView は常駐中のメモリの大半を占めるので、最初に開くときまで作らない。
/// Windows ではイベントハンドラーの中で作るとデッドロックするため、別のタスクで作る。
fn show_main_window(app: &AppHandle, tab: &'static str) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            let _ = app.emit("show-tab", tab);
        } else if create_main_window(&app, tab).is_err() {
            log::error!("ウィンドウを開けません");
        }
    });
}

fn create_main_window(app: &AppHandle, tab: &str) -> tauri::Result<()> {
    let mut config = app.config().app.windows[0].clone();
    config.url = WebviewUrl::App(format!("index.html#{tab}").into());
    let window = WebviewWindowBuilder::from_config(app, &config)?
        .on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                let _ = window.show();
                let _ = window.set_focus();
            }
        })
        .build()?;
    let window_for_event = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window_for_event.emit("window-closing", ());
            let _ = window_for_event.hide();
        }
    });
    Ok(())
}

async fn set_pause_state(app: &AppHandle, paused: bool, minutes: Option<u64>) {
    let Some(state) = app.try_state::<SharedState>() else {
        return;
    };
    {
        let mut guard = state.lock().await;
        let paused_until = if paused {
            minutes.map(|m| Utc::now().timestamp() + (m as i64) * 60)
        } else {
            None
        };
        guard.persisted.paused = paused;
        guard.persisted.paused_until = paused_until;
        match (paused, minutes) {
            (true, Some(minutes)) => log::info!("{minutes} 分間の一時停止"),
            (true, None) => log::info!("再開するまで一時停止"),
            (false, _) => log::info!("一時停止から再開"),
        }
        if paused {
            guard.status.kind = PollStatusKind::Paused;
            guard.status.message = paused_message(paused_until);
            guard.status.paused = true;
            guard.status.paused_until = paused_until.and_then(format_paused_until);
            guard.status.tray_label = paused_tray_label(paused_until);
        } else {
            guard.status.paused = false;
            guard.status.paused_until = None;
            guard.status.kind = PollStatusKind::Idle;
            guard.status.message = "自動確認を再開しました".into();
            guard.status.tray_label = PollStatusKind::Idle.tray_label().into();
        }
        let _ = save_persisted_state(&guard.data_dir, &guard.persisted);
    }
    if let Some(control) = app.try_state::<Arc<PollControl>>() {
        if !paused {
            control.poll_immediately.store(true, Ordering::SeqCst);
        }
        control.wake.notify_one();
    }
    emit_refresh(app);
    update_tray(app).await;
}

async fn toggle_pause_state(app: &AppHandle) {
    let Some(state) = app.try_state::<SharedState>() else {
        return;
    };
    let next_paused = !state.lock().await.persisted.paused;
    set_pause_state(app, next_paused, None).await;
}

/// メモリにキーがなければキーチェーンから読む。キーチェーンがロック中だった場合も次の確認で読み直す。
/// どちらにもなければ `MissingApiKey` を返す。
async fn ensure_api_key(state: &SharedState, settings: &mut Settings) -> Result<(), ApiError> {
    if !settings.api_key.is_empty() {
        return Ok(());
    }
    let dir = state.lock().await.data_dir.clone();
    let key = tauri::async_runtime::spawn_blocking(move || keychain::load_api_key(&dir))
        .await
        .map_err(|err| ApiError::Keychain(err.to_string()))??;
    let mut guard = state.lock().await;
    if guard.settings.api_key.is_empty() {
        guard.settings.api_key = key;
    }
    settings.api_key = guard.settings.api_key.clone();
    if settings.api_key.trim().is_empty() {
        return Err(ApiError::MissingApiKey);
    }
    Ok(())
}

fn joined_ids(notifications: &[Notification]) -> String {
    let ids: Vec<String> = notifications.iter().map(|item| item.id.to_string()).collect();
    ids.join(", ")
}

async fn run_poll_cycle(app: &AppHandle, state: &SharedState, manual: bool) {
    let control = app.state::<Arc<PollControl>>();
    let _running = control.running.lock().await;
    let (client, mut settings, full_check, reminder_due, before) = {
        let mut guard = state.lock().await;
        if guard.persisted.paused
            && is_snooze_expired(guard.persisted.paused_until, Utc::now().timestamp())
        {
            guard.persisted.paused = false;
            guard.persisted.paused_until = None;
            log::info!("一時停止の期限が過ぎたので再開");
            let _ = save_persisted_state(&guard.data_dir, &guard.persisted);
        }
        if guard.persisted.paused && !manual {
            return;
        }
        let before = (guard.status.clone(), guard.recent.clone(), guard.persisted.reminders.clone());
        let reminder_due = guard.persisted.reminders.is_due(Utc::now().timestamp());
        // 自動確認は短い間隔で走るので、確認中の表示は利用者が頼んだときだけ出す。
        if manual {
            guard.status.kind = PollStatusKind::Polling;
            guard.status.message = "お知らせを確認しています".into();
            guard.status.paused = guard.persisted.paused;
            guard.status.paused_until = guard.persisted.paused_until.and_then(format_paused_until);
            guard.status.tray_label = if guard.persisted.paused {
                paused_tray_label(guard.persisted.paused_until)
            } else {
                PollStatusKind::Polling.tray_label().into()
            };
        }
        (guard.client.clone(), guard.settings.clone(), guard.full_check, reminder_due, before)
    };
    if manual {
        emit_refresh(app);
        update_tray(app).await;
    }

    let mut dedup = {
        let guard = state.lock().await;
        guard.persisted.dedup.clone()
    };

    let result = match ensure_api_key(state, &mut settings).await {
        Ok(()) => match full_check {
            // 再通知の前には、Backlog で既読になっていないかを一覧で確かめる。
            Some(last) if !manual && !reminder_due => {
                poll_if_changed(&client, &settings, &mut dedup, last).await
            }
            _ => poll_once(&client, &settings, &mut dedup).await.map(Some),
        },
        Err(err) => Err(err),
    };
    match result {
        Ok(outcome) => {
            let (due, reminders) = {
                let mut guard = state.lock().await;
                guard.log_check(Ok(()));
                // 応答を待つ間に一時停止や再開があるので、ここで読む。
                let paused = guard.persisted.paused;
                let paused_until = guard.persisted.paused_until;
                let mut reminders = Vec::new();
                if let Some(outcome) = &outcome {
                    guard.persisted.dedup = dedup;
                    reminders = guard.due_reminders(&outcome.read_ids, Utc::now().timestamp());
                    let _ = save_persisted_state(&guard.data_dir, &guard.persisted);
                    guard.list_unread(&outcome.unread);
                    guard.full_check = Some(outcome.full_check);
                }
                let unread_count = guard.recent.len();
                guard.status = AppStatus {
                    kind: if paused { PollStatusKind::Paused } else { PollStatusKind::Ok },
                    message: match &outcome {
                        Some(outcome) if outcome.baseline_recorded => {
                            "次の新着から通知します".into()
                        }
                        Some(outcome) if !outcome.new_notifications.is_empty() => {
                            format!("新着 {} 件を検知しました", outcome.new_notifications.len())
                        }
                        _ => "新着なし".into(),
                    },
                    paused,
                    paused_until: paused_until.and_then(format_paused_until),
                    last_checked_at: Some(now_label()),
                    tray_label: if paused {
                        paused_tray_label(paused_until)
                    } else {
                        PollStatusKind::Ok.tray_label().into()
                    },
                    unread_count,
                };
                let new_notifications = outcome.map_or_else(Vec::new, |it| it.new_notifications);
                if !new_notifications.is_empty() {
                    log::info!(
                        "新着 {} 件、未読 {unread_count} 件（新着の ID: {}）",
                        new_notifications.len(),
                        joined_ids(&new_notifications)
                    );
                }
                (guard.due_notifications(new_notifications), reminders)
            };

            if !due.is_empty() {
                log::info!("{} 件を通知（ID: {}）", due.len(), joined_ids(&due));
            }
            if !reminders.is_empty() {
                let ids: Vec<String> = reminders.iter().map(|it| it.id.to_string()).collect();
                log::info!("{} 件を再通知（ID: {}）", reminders.len(), ids.join(", "));
            }
            let mut notifications = build_os_notifications(&settings.host, &due);
            notifications.extend(reminders.into_iter().map(|it| it.notification));
            spawn_show(app, notifications);
        }
        Err(err) => {
            let mut guard = state.lock().await;
            guard.log_check(Err(&err));
            let paused = guard.persisted.paused;
            let paused_until = guard.persisted.paused_until;
            if matches!(err, ApiError::MissingApiKey) {
                guard.recent.clear();
            }
            let unread_count = guard.recent.len();
            guard.status = status_from_error(&err, paused, paused_until, unread_count);
        }
    }

    let changed = {
        let guard = state.lock().await;
        guard.status != before.0
            || guard.recent != before.1
            || guard.persisted.reminders != before.2
    };
    if manual {
        // 前の失敗で延ばした待ち時間を、今の結果で決め直させる。
        control.wake.notify_one();
    }
    if manual || changed {
        emit_refresh(app);
    }
    update_tray(app).await;
}

/// 初めての通知は利用者が許可に答えるまで終わらないので、確認の処理を待たせない。
fn spawn_show(app: &AppHandle, notifications: Vec<OsNotification>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for notification in &notifications {
            if os_notification::show(&app, notification).await.is_err() {
                log::error!("通知を出せません");
            }
        }
    });
}

fn spawn_manual_check(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        run_poll_cycle(&app, &app.state::<SharedState>(), true).await;
    });
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_tray_menu(app, false, "待機中", &[], None)?;
    let tray_icon = load_png_icon(include_bytes!("../icons/menu/tray.png"))?;

    TrayIconBuilder::with_id("main-tray")
        .icon_templated(tray_icon)
        .menu(&menu)
        .tooltip("Backbell")
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| {
            let id = event.id.as_ref();
            if let Some(raw_id) = id.strip_prefix("notif-") {
                if let Ok(notif_id) = raw_id.parse::<u64>() {
                    let handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        open_notification_by_id(&handle, notif_id).await;
                    });
                }
                return;
            }
            match id {
                "open-inbox" => show_main_window(app, "inbox"),
                "settings" => show_main_window(app, "settings"),
                "check" => spawn_manual_check(app),
                "pause" => {
                    let handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        toggle_pause_state(&handle).await;
                    });
                }
                "snooze-30" => {
                    let handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        set_pause_state(&handle, true, Some(30)).await;
                    });
                }
                "snooze-60" => {
                    let handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        set_pause_state(&handle, true, Some(60)).await;
                    });
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .build(app)?;
    Ok(())
}

/// タイマーは Mac のスリープ中に進まないので、この間隔で時計を見直す。
const REMINDER_CLOCK_CHECK: Duration = Duration::from_secs(15);

/// 次の再通知の時刻まで待つ。予約がなければ終わらない。
async fn reminder_due(state: &SharedState) {
    loop {
        let next_at = state.lock().await.persisted.reminders.next_at();
        let Some(at) = next_at else {
            return std::future::pending().await;
        };
        let Ok(remaining @ 1..) = u64::try_from(at - Utc::now().timestamp()) else {
            return;
        };
        tokio::time::sleep(Duration::from_secs(remaining).min(REMINDER_CLOCK_CHECK)).await;
    }
}

/// `opened_by_user` のときは、設定が済んでいてもウィンドウを開く。開かないと、起動したことが分からない。
fn spawn_poll_loop(
    app: AppHandle,
    state: SharedState,
    control: Arc<PollControl>,
    opened_by_user: bool,
) {
    tauri::async_runtime::spawn(async move {
        // 一時停止中は確認が走らないので、保存済みキーの有無はここで画面に反映する。
        let mut settings = state.lock().await.settings.clone();
        let mut needs_setup = settings.host.trim().is_empty();
        if let Err(err) = ensure_api_key(&state, &mut settings).await {
            needs_setup |= matches!(err, ApiError::MissingApiKey);
            let mut guard = state.lock().await;
            guard.log_check(Err(&err));
            let unread_count = guard.recent.len();
            guard.status = status_from_error(
                &err,
                guard.persisted.paused,
                guard.persisted.paused_until,
                unread_count,
            );
        }
        if needs_setup || opened_by_user {
            show_main_window(&app, "inbox");
        }
        emit_refresh(&app);
        update_tray(&app).await;

        loop {
            run_poll_cycle(&app, &state, false).await;
            loop {
                let (paused, paused_until, failed, interval) = {
                    let guard = state.lock().await;
                    (
                        guard.persisted.paused,
                        guard.persisted.paused_until,
                        guard.status.kind.is_failure(),
                        guard.status.kind.next_check_secs(
                            guard
                                .settings
                                .poll_interval_secs
                                .max(crate::settings::MIN_POLL_INTERVAL_SECS),
                        ),
                    )
                };

                if paused {
                    if let Some(until) = paused_until {
                        let remaining = (until - Utc::now().timestamp()).max(1) as u64;
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_secs(remaining)) => break,
                            _ = control.wake.notified() => {
                                if control.poll_immediately.swap(false, Ordering::SeqCst) {
                                    break;
                                }
                            }
                        }
                    } else {
                        control.wake.notified().await;
                        if control.poll_immediately.swap(false, Ordering::SeqCst) {
                            break;
                        }
                    }
                } else {
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(interval)) => break,
                        // 失敗した後は、時刻を過ぎた予約が残っていても間隔を空けて確認し直す。
                        _ = reminder_due(&state), if !failed => break,
                        _ = control.wake.notified() => {
                            if control.poll_immediately.swap(false, Ordering::SeqCst) {
                                break;
                            }
                        }
                    }
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let control = Arc::new(PollControl {
        wake: Notify::new(),
        poll_immediately: AtomicBool::new(false),
        running: Mutex::new(()),
        tray: Mutex::new(None),
    });

    let builder = tauri::Builder::default();
    // 2 つ目の起動をほかの準備より先に見つけるため、最初に登録する。
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
        if !args.iter().any(|arg| arg == AUTOSTART_ARG) {
            show_main_window(app, "inbox");
        }
    }));
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .manage(control.clone())
        .invoke_handler(tauri::generate_handler![
            get_settings,
            set_host,
            set_api_key,
            set_poll_interval,
            set_notify_assigned,
            get_appearance,
            set_appearance,
            get_status,
            get_recent_notifications,
            get_open_error,
            test_connection,
            send_test_notification,
            open_api_key_page,
            get_autostart,
            set_autostart,
            check_now,
            pause_for,
            resume_polling,
            hide_window,
            open_notification,
            mark_notification_read,
            open_link,
            get_reminders,
            remind_later,
            cancel_reminder,
            updater::check_update,
            updater::install_update
        ])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            // ログのファイルを作れなくても通知はできるので、起動を続ける。
            let _ = app.handle().plugin(logging::plugin());
            log::info!(
                "起動: Backbell {}（{} {}）",
                app.package_info().version,
                std::env::consts::OS,
                std::env::consts::ARCH
            );

            // 設定や状態を読めなかったことも残せるように、ログの準備の後に読む。
            let runtime = RuntimeState::new(data_dir())?;
            let theme = runtime.settings.appearance.theme();
            let shared: SharedState = Arc::new(Mutex::new(runtime));
            app.manage(shared.clone());
            os_notification::init(app.handle(), open_click_target)?;

            app.set_theme(theme);
            setup_tray(app.handle())?;

            let opened_by_user = !std::env::args().any(|arg| arg == AUTOSTART_ARG);
            if opened_by_user {
                add_autostart_arg(app.handle());
            }
            let handle = app.handle().clone();
            spawn_poll_loop(handle, shared, control.clone(), opened_by_user);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| match event {
            RunEvent::Exit => log::info!("終了"),
            // 起動中に Finder や Spotlight から開き直したとき。
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show_main_window(_app, "inbox"),
            _ => {}
        });
}

/// Re-exports used by integration tests. Not part of the product UI.
pub mod testing {
    pub use crate::backlog::{parse_notifications, unread_only, BacklogClient, Notification};
    pub use crate::dedup::DedupState;
    pub use crate::poller::{
        build_os_notifications, load_persisted_state, poll_if_changed, poll_once,
        OsNotification, PollStatusKind,
    };
    pub use crate::settings::Settings;
    pub use crate::urls::{api_key_settings_url, issue_url, notification_target_url};
}
