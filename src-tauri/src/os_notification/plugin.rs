//! macOS 以外の OS 通知。クリックには対応していない。

use crate::poller::{ClickTarget, OsNotification};
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

pub fn init(app: &AppHandle, _on_click: fn(&AppHandle, ClickTarget)) -> tauri::Result<()> {
    app.plugin(tauri_plugin_notification::init())
}

pub async fn show(app: &AppHandle, notification: &OsNotification) -> Result<(), String> {
    app.notification()
        .builder()
        .title(&notification.title)
        .body(&notification.body)
        .show()
        .map_err(|err| err.to_string())
}
