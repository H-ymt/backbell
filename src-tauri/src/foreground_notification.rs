//! macOS は、前面にいるアプリの通知をバナーで出すかをアプリの delegate に尋ね、答えがなければ出さない。
//! tauri-plugin-notification が使う mac-notification-sys の delegate は答えを持たないので、ここで足す。

use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{sel, Encode};
use std::ffi::CString;

extern "C-unwind" fn should_present(
    _this: *mut AnyObject,
    _cmd: Sel,
    _center: *mut AnyObject,
    _notification: *mut AnyObject,
) -> Bool {
    Bool::YES
}

/// 最初の通知を送る前に一度だけ呼ぶ。delegate が見つからないか、すでに答えを持っていれば false を返す。
pub fn enable() -> bool {
    let Some(class) = AnyClass::get(c"NotificationCenterDelegate") else {
        return false;
    };
    let types = CString::new(format!("{}@:@@", Bool::ENCODING)).expect("NUL を含まない");
    // SAFETY: should_present の引数と戻り値は
    // userNotificationCenter:shouldPresentNotification: と types に一致する。
    unsafe {
        let imp = std::mem::transmute::<
            extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject) -> Bool,
            Imp,
        >(should_present);
        class_addMethod(
            std::ptr::from_ref(class).cast_mut(),
            sel!(userNotificationCenter:shouldPresentNotification:),
            imp,
            types.as_ptr(),
        )
        .as_bool()
    }
}

#[cfg(test)]
mod tests {
    /// 依存の更新で delegate の名前や中身が変わると、前面のバナーが黙って出なくなる。
    #[test]
    fn library_delegate_accepts_the_answer() {
        assert!(super::enable());
    }
}
