use crate::PollControl;
use std::sync::Arc;
use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};

async fn find_update(app: &AppHandle) -> Result<Option<Update>, String> {
    let updater = app.updater().map_err(|err| err.to_string())?;
    updater
        .check()
        .await
        .map_err(|err| {
            log::warn!("更新の確認に失敗");
            format!("更新を確認できませんでした: {err}")
        })
}

/// 新しい版があれば、そのバージョン番号を返す。
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    Ok(find_update(&app).await?.map(|update| update.version))
}

/// 最新版に入れ替えて再起動する。成功した場合は戻らない。
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    control: tauri::State<'_, Arc<PollControl>>,
) -> Result<(), String> {
    let update = find_update(&app)
        .await?
        .ok_or_else(|| "すでに最新版です".to_string())?;
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|err| {
            log::warn!("更新のダウンロードに失敗");
            format!("更新をダウンロードできませんでした: {err}")
        })?;
    // 確認の途中で終了すると、通知済みの記録が state.json に残らないことがある。
    let _running = control.running.lock().await;
    update
        .install(bytes)
        .map_err(|err| {
            log::error!("更新のインストールに失敗");
            format!("更新をインストールできませんでした: {err}")
        })?;
    app.restart()
}
