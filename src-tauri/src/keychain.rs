//! API キーを OS のキーチェーン（macOS Keychain / Windows Credential Manager）に保存する。
//! OS が許可ダイアログを出して待つことがあるため、非同期処理からは `spawn_blocking` で呼ぶ。

use crate::error::ApiError;
use keyring::v1::{Entry, Error};
use std::path::Path;

const SERVICE: &str = "io.github.h-ymt.backbell";

/// 検証用にデータディレクトリを差し替えたとき、本来のキーを上書きしないよう保存先ごとに分ける。
fn entry(data_dir: &Path) -> Result<Entry, Error> {
    Entry::new(SERVICE, &data_dir.to_string_lossy())
}

/// 未保存なら空文字列を返す。
pub fn load_api_key(data_dir: &Path) -> Result<String, ApiError> {
    match entry(data_dir).and_then(|entry| entry.get_password()) {
        Ok(key) => Ok(key),
        Err(Error::NoEntry) => Ok(String::new()),
        Err(err) => Err(ApiError::Keychain(err.to_string())),
    }
}

pub fn save_api_key(data_dir: &Path, api_key: &str) -> Result<(), ApiError> {
    entry(data_dir)
        .and_then(|entry| entry.set_password(api_key))
        .map_err(|err| ApiError::Keychain(err.to_string()))
}
