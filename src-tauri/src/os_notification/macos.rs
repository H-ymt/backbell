//! macOS は、UNUserNotificationCenter を一度でも使ったアプリからの NSUserNotification を拒否する。
//! 許可の状態を読むだけでも拒否が始まるので、NSUserNotification を使うクレートを足さない。

use crate::poller::{ClickTarget, OsNotification};
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_foundation::{ns_string, NSDictionary, NSError, NSString, NSUUID};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use std::sync::Mutex;
use tauri::AppHandle;
use tokio::sync::oneshot;

type OnClick = fn(&AppHandle, ClickTarget);

struct Ivars {
    app: AppHandle,
    on_click: OnClick,
}

define_class!(
    // SAFETY: NSObject に継承の制約はなく、Delegate は Drop を実装しない。
    #[unsafe(super(NSObject))]
    #[name = "BackbellNotificationDelegate"]
    #[ivars = Ivars]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// 答えなければ、アプリが前面にある間は通知が出ない。
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive_response(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &DynBlock<dyn Fn()>,
        ) {
            match click_target(response) {
                Some(target) => (self.ivars().on_click)(&self.ivars().app, target),
                None => log::error!("クリックされた通知の開き先を読めません"),
            }
            completion.call(());
        }
    }
);

fn click_target(response: &UNNotificationResponse) -> Option<ClickTarget> {
    let info = response.notification().request().content().userInfo();
    let target = info
        .objectForKey(ns_string!("target"))?
        .downcast::<NSString>()
        .ok()?;
    serde_json::from_str(&target.to_string()).ok()
}

/// .app の外で UNUserNotificationCenter を使うと例外で落ちる。
fn runs_in_app_bundle() -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        exe.ancestors()
            .nth(3)
            .is_some_and(|bundle| bundle.extension().is_some_and(|ext| ext == "app"))
    })
}

/// 通知のクリックで起動したときのクリックも受け取れるように、起動が終わる前に呼ぶ。
pub fn init(app: &AppHandle, on_click: OnClick) -> tauri::Result<()> {
    if !runs_in_app_bundle() {
        log::warn!(".app の外で動いているので、通知は出ません");
        return Ok(());
    }
    let delegate = Delegate::alloc().set_ivars(Ivars {
        app: app.clone(),
        on_click,
    });
    // SAFETY: NSObject の init の型と一致する。
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    UNUserNotificationCenter::currentNotificationCenter()
        .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // setDelegate は弱参照しか持たない。アプリが終わるまで使うので解放しない。
    std::mem::forget(delegate);
    Ok(())
}

/// まだ尋ねていなければ利用者に許可を求め、答えを待つ。
fn request_authorization() -> oneshot::Receiver<bool> {
    let (sender, receiver) = oneshot::channel();
    let sender = Mutex::new(Some(sender));
    let handler = RcBlock::new(move |granted: Bool, error: *mut NSError| {
        // SAFETY: macOS は呼び出しの間、有効なエラーか null を渡す。
        if let Some(error) = unsafe { error.as_ref() } {
            log::warn!("通知の許可を得られません: コード {}", error.code());
        }
        if let Some(sender) = sender.lock().ok().and_then(|mut sender| sender.take()) {
            let _ = sender.send(granted.as_bool());
        }
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &handler);
    receiver
}

fn add_request(
    notification: &OsNotification,
) -> Result<oneshot::Receiver<Result<(), String>>, String> {
    let target = serde_json::to_string(&notification.target).map_err(|err| err.to_string())?;
    let info = NSDictionary::from_slices(
        &[ns_string!("target")],
        &[&*NSString::from_str(&target)],
    );
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notification.title));
    content.setBody(&NSString::from_str(&notification.body));
    // SAFETY: 型引数は実行時の表現に影響せず、NSString はどちらも property list の値である。
    unsafe {
        let info: &NSDictionary<AnyObject, AnyObject> =
            &*Retained::as_ptr(&info).cast::<NSDictionary<AnyObject, AnyObject>>();
        content.setUserInfo(info);
    }
    // 同じ識別子で送ると、残っている通知が置き換わる。
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSUUID::new().UUIDString(),
        &content,
        None,
    );

    let (sender, receiver) = oneshot::channel();
    let sender = Mutex::new(Some(sender));
    let handler = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: macOS は呼び出しの間、有効なエラーか null を渡す。
        let result = match unsafe { error.as_ref() } {
            Some(error) => {
                log::warn!("macOS が通知を受け付けません: コード {}", error.code());
                Err(error.localizedDescription().to_string())
            }
            None => Ok(()),
        };
        if let Some(sender) = sender.lock().ok().and_then(|mut sender| sender.take()) {
            let _ = sender.send(result);
        }
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, Some(&handler));
    Ok(receiver)
}

/// 初めて呼んだときは、利用者が許可の確認に答えるまで終わらない。
pub async fn show(_app: &AppHandle, notification: &OsNotification) -> Result<(), String> {
    if !runs_in_app_bundle() {
        return Err("通知は、ビルドした Backbell.app から起動したときだけ出せます".into());
    }
    if !request_authorization().await.unwrap_or(false) {
        log::warn!("通知が許可されていません");
        return Err(
            "通知が許可されていません。システム設定の「通知」で Backbell を許可してください".into(),
        );
    }
    add_request(notification)?
        .await
        .map_err(|err| err.to_string())?
}
