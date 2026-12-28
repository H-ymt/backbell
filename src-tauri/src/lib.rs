mod backlog;
mod dedup;
mod error;
#[cfg(target_os = "macos")]
mod foreground_notification;
mod keychain;
mod poller;
mod settings;
mod updater;
mod urls;

use crate::backlog::NotificationItem;
use crate::error::{ApiError, ConnectionTestResult};
use crate::poller::{
    notification_body, notification_title, now_label, poll_once, save_persisted_state,
    status_from_error, to_items, tray_label_for, AppStatus, RuntimeState, SharedState,
};
use crate::settings::{
    data_dir, resolve_api_key, save_settings as persist_settings, PublicSettings, Settings,
};
use crate::urls::notification_target_url;
use std::sync::Arc;
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{IconMenuItem, MenuBuilder, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::{Mutex, Notify};

struct PollControl {
    wake: Notify,
    /// 確認を一度に 1 つだけ進める。重なると同じお知らせを二度通知する。
    running: Mutex<()>,
}

struct TrayMenuHandles {
    pause: IconMenuItem<tauri::Wry>,
    status: MenuItem<tauri::Wry>,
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

#[tauri::command]
async fn get_settings(state: tauri::State<'_, SharedState>) -> Result<PublicSettings, String> {
    let guard = state.lock().await;
    Ok(guard.settings.public_view())
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
    host: String,
    api_key: String,
    poll_interval_secs: u64,
) -> Result<PublicSettings, String> {
    let mut next = Settings {
        host,
        api_key: String::new(),
        poll_interval_secs,
    };
    next.validate_and_normalize()?;
    if !api_key.trim().is_empty() {
        let dir = state.lock().await.data_dir.clone();
        let key = api_key.clone();
        tauri::async_runtime::spawn_blocking(move || keychain::save_api_key(&dir, &key))
            .await
            .map_err(|err| err.to_string())?
            .map_err(|err| err.to_string())?;
    }
    let mut guard = state.lock().await;
    next.api_key = resolve_api_key(&guard.settings.api_key, &api_key);
    persist_settings(&guard.data_dir, &next)?;
    guard.settings = next;
    drop(guard);
    emit_refresh(&app);
    update_tray(&app).await;
    run_poll_cycle(&app, &state, true).await;
    let guard = state.lock().await;
    Ok(guard.settings.public_view())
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
async fn test_connection(
    state: tauri::State<'_, SharedState>,
    host: String,
    api_key: String,
) -> Result<ConnectionTestResult, String> {
    let guard = state.lock().await;
    let key = resolve_api_key(&guard.settings.api_key, &api_key);
    let host = if host.trim().is_empty() {
        guard.settings.host.clone()
    } else {
        host
    };
    match guard.client.fetch_myself(&host, &key).await {
        Ok(user) => Ok(ConnectionTestResult::success(user.name, user.user_id)),
        Err(err) => Ok(ConnectionTestResult::failure(err.to_string())),
    }
}

#[tauri::command]
fn send_test_notification(app: AppHandle) -> Result<(), String> {
    app.notification()
        .builder()
        .title("Backbell のテスト通知")
        .body("新しいお知らせが届くと、このように表示されます")
        .show()
        .map_err(|err| err.to_string())
}

#[tauri::command]
async fn check_now(app: AppHandle, state: tauri::State<'_, SharedState>) -> Result<AppStatus, String> {
    run_poll_cycle(&app, &state, true).await;
    let guard = state.lock().await;
    Ok(guard.status.clone())
}

#[tauri::command]
async fn toggle_pause(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
) -> Result<AppStatus, String> {
    toggle_pause_state(&app).await;
    let guard = state.lock().await;
    Ok(guard.status.clone())
}

#[tauri::command]
async fn open_notification(
    app: AppHandle,
    state: tauri::State<'_, SharedState>,
    id: u64,
) -> Result<String, String> {
    let guard = state.lock().await;
    let item = guard
        .recent
        .iter()
        .find(|item| item.id == id)
        .cloned()
        .ok_or_else(|| "お知らせが見つかりません".to_string())?;
    drop(guard);
    app.opener()
        .open_url(&item.url, None::<&str>)
        .map_err(|err| err.to_string())?;
    Ok(item.url)
}

fn emit_refresh(app: &AppHandle) {
    let _ = app.emit("status-changed", ());
    let _ = app.emit("notifications-updated", ());
}

async fn update_tray(app: &AppHandle) {
    let Some(state) = app.try_state::<SharedState>() else {
        return;
    };
    let (paused, tray_label) = {
        let guard = state.lock().await;
        (
            guard.persisted.paused,
            guard.status.tray_label.clone(),
        )
    };
    let tooltip = format!("Backbell: {tray_label}");
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(&tooltip));
    }
    if let Some(handles) = app.try_state::<TrayMenuHandles>() {
        let pause_label = if paused { "再開" } else { "一時停止" };
        let _ = handles.pause.set_text(pause_label);
        let icon_bytes: &[u8] = if paused {
            include_bytes!("../icons/menu/play.png")
        } else {
            include_bytes!("../icons/menu/pause.png")
        };
        if let Ok(icon) = load_png_icon(icon_bytes) {
            let _ = handles.pause.set_icon_templated(Some(icon));
        }
        let _ = handles.status.set_text(tray_label);
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn show_main_window_tab(app: &AppHandle, tab: &str) {
    show_main_window(app);
    let _ = app.emit("show-tab", tab);
}

async fn toggle_pause_state(app: &AppHandle) {
    let Some(state) = app.try_state::<SharedState>() else {
        return;
    };
    {
        let mut guard = state.lock().await;
        guard.persisted.paused = !guard.persisted.paused;
        if guard.persisted.paused {
            guard.status.kind = "paused".into();
            guard.status.message = "自動確認を一時停止しています".into();
            guard.status.paused = true;
            guard.status.tray_label = tray_label_for("paused", true);
        } else {
            guard.status.paused = false;
            guard.status.kind = "idle".into();
            guard.status.message = "自動確認を再開しました".into();
            guard.status.tray_label = tray_label_for("idle", false);
        }
        let _ = save_persisted_state(&guard.data_dir, &guard.persisted);
    }
    emit_refresh(app);
    update_tray(app).await;
}

/// メモリにキーがなければキーチェーンから読む。キーチェーンがロック中だった場合も次の確認で読み直す。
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
    Ok(())
}

async fn run_poll_cycle(app: &AppHandle, state: &SharedState, manual: bool) {
    let control = app.state::<Arc<PollControl>>();
    let _running = control.running.lock().await;
    let (client, mut settings, paused) = {
        let mut guard = state.lock().await;
        if guard.persisted.paused && !manual {
            return;
        }
        if guard.persisted.paused && manual {
            // Manual check is allowed while paused, matching "今すぐ確認".
        }
        guard.status.kind = "polling".into();
        guard.status.message = "お知らせを確認しています".into();
        guard.status.tray_label = tray_label_for("polling", guard.persisted.paused);
        (
            guard.client.clone(),
            guard.settings.clone(),
            guard.persisted.paused,
        )
    };
    emit_refresh(app);
    update_tray(app).await;

    let mut dedup = {
        let guard = state.lock().await;
        guard.persisted.dedup.clone()
    };

    let result = match ensure_api_key(state, &mut settings).await {
        Ok(()) => poll_once(&client, &settings, &mut dedup).await,
        Err(err) => Err(err),
    };
    match result {
        Ok(outcome) => {
            let items = to_items(&settings.host, &outcome.unread);
            {
                let mut guard = state.lock().await;
                guard.persisted.dedup = dedup;
                let _ = save_persisted_state(&guard.data_dir, &guard.persisted);
                guard.recent = items;
                guard.status = AppStatus {
                    kind: if paused { "paused".into() } else { "ok".into() },
                    message: if outcome.baseline_recorded {
                        format!(
                            "次の新着から通知します（未読 {} 件）",
                            outcome.unread.len()
                        )
                    } else if outcome.new_notifications.is_empty() {
                        format!("新着なし（未読 {} 件）", outcome.unread.len())
                    } else {
                        format!("新着 {} 件を検知しました", outcome.new_notifications.len())
                    },
                    paused,
                    last_checked_at: Some(now_label()),
                    tray_label: tray_label_for(if paused { "paused" } else { "ok" }, paused),
                };
            }

            for item in &outcome.new_notifications {
                let _ = app
                    .notification()
                    .builder()
                    .title(notification_title(item))
                    .body(notification_body(item))
                    .show();
                if let Ok(url) = notification_target_url(&settings.host, item) {
                    log::info!("new notification {} -> {}", item.id, url);
                }
            }
        }
        Err(err) => {
            let mut guard = state.lock().await;
            let paused = guard.persisted.paused;
            guard.status = status_from_error(&err, paused);
            if matches!(err, ApiError::MissingApiKey) {
                guard.recent.clear();
            }
        }
    }

    emit_refresh(app);
    update_tray(app).await;
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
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
    let pause_i = templated_icon_item(
        app,
        "pause",
        "一時停止",
        include_bytes!("../icons/menu/pause.png"),
        None,
    )?;
    let status_i = MenuItem::with_id(app, "status", "待機中", false, None::<&str>)?;
    let settings_i = templated_icon_item(
        app,
        "settings",
        "設定...",
        include_bytes!("../icons/menu/settings.png"),
        Some("CmdOrCtrl+,"),
    )?;
    let quit_i = MenuItem::with_id(app, "quit", "終了", true, Some("CmdOrCtrl+Q"))?;

    let app_label = MenuItem::with_id(app, "app-label", "Backbell", false, None::<&str>)?;

    let menu = MenuBuilder::new(app)
        .item(&app_label)
        .separator()
        .item(&open_i)
        .item(&check_i)
        .item(&pause_i)
        .separator()
        .item(&status_i)
        .separator()
        .item(&settings_i)
        .separator()
        .item(&quit_i)
        .build()?;

    app.manage(TrayMenuHandles {
        pause: pause_i,
        status: status_i,
    });

    let tray_icon = load_png_icon(include_bytes!("../icons/menu/tray.png"))?;

    TrayIconBuilder::with_id("main-tray")
        .icon_templated(tray_icon)
        .menu(&menu)
        .tooltip("Backbell")
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open-inbox" => show_main_window_tab(app, "inbox"),
            "settings" => show_main_window_tab(app, "settings"),
            "check" => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(state) = handle.try_state::<SharedState>() {
                        run_poll_cycle(&handle, &state, true).await;
                    }
                });
            }
            "pause" => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    toggle_pause_state(&handle).await;
                });
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}

fn spawn_poll_loop(app: AppHandle, state: SharedState, control: Arc<PollControl>) {
    tauri::async_runtime::spawn(async move {
        // Initial poll shortly after launch so missing-key state is visible.
        tokio::time::sleep(Duration::from_secs(1)).await;
        // 一時停止中は確認が走らないので、保存済みキーの有無はここで画面に反映する。
        let mut settings = state.lock().await.settings.clone();
        if let Err(err) = ensure_api_key(&state, &mut settings).await {
            let mut guard = state.lock().await;
            guard.status = status_from_error(&err, guard.persisted.paused);
        }
        emit_refresh(&app);
        loop {
            run_poll_cycle(&app, &state, false).await;
            let interval = {
                let guard = state.lock().await;
                guard.settings.poll_interval_secs.max(crate::settings::MIN_POLL_INTERVAL_SECS)
            };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(interval)) => {}
                _ = control.wake.notified() => {}
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_dir = data_dir();
    let runtime = RuntimeState::new(data_dir).expect("runtime state");
    let shared: SharedState = Arc::new(Mutex::new(runtime));
    let control = Arc::new(PollControl {
        wake: Notify::new(),
        running: Mutex::new(()),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(shared.clone())
        .manage(control.clone())
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_status,
            get_recent_notifications,
            test_connection,
            send_test_notification,
            check_now,
            toggle_pause,
            open_notification,
            updater::check_update,
            updater::install_update
        ])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                if !foreground_notification::enable() {
                    log::warn!("前面にいる間は通知バナーが出ません");
                }
            }

            setup_tray(app.handle())?;

            if let Some(window) = app.get_webview_window("main") {
                let window_for_event = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window_for_event.hide();
                    }
                });
            }

            let handle = app.handle().clone();
            spawn_poll_loop(handle, shared.clone(), control.clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Re-exports used by integration tests. Not part of the product UI.
pub mod testing {
    pub use crate::backlog::{parse_notifications, unread_only, BacklogClient, Notification};
    pub use crate::dedup::DedupState;
    pub use crate::poller::poll_once;
    pub use crate::settings::Settings;
    pub use crate::urls::{issue_url, notification_target_url};
}
