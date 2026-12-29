//! tauri-plugin-notification の permission_state はデスクトップでは常に許可を返すので、macOS に直接尋ねる。

use block2::RcBlock;
use objc2_user_notifications::{
    UNAuthorizationStatus, UNNotificationSettings, UNUserNotificationCenter,
};
use std::ptr::NonNull;
use std::sync::Mutex;
use tokio::sync::oneshot;

/// .app の外で UNUserNotificationCenter を使うと例外で落ちる。
fn runs_in_app_bundle() -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        exe.ancestors()
            .nth(3)
            .is_some_and(|bundle| bundle.extension().is_some_and(|ext| ext == "app"))
    })
}

fn request_status() -> oneshot::Receiver<UNAuthorizationStatus> {
    let (sender, receiver) = oneshot::channel();
    let sender = Mutex::new(Some(sender));
    let handler = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        // SAFETY: macOS は呼び出しの間、有効な設定を渡す。
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        if let Some(sender) = sender.lock().ok().and_then(|mut sender| sender.take()) {
            let _ = sender.send(status);
        }
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getNotificationSettingsWithCompletionHandler(&handler);
    receiver
}

/// 利用者が通知を拒否しているか。まだ尋ねていない場合と、調べられない場合は false を返す。
pub async fn is_denied() -> bool {
    if !runs_in_app_bundle() {
        return false;
    }
    matches!(request_status().await, Ok(UNAuthorizationStatus::Denied))
}
