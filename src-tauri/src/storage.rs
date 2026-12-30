//! 設定と状態の JSON ファイルの読み書き。失敗はログに残す。

use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// 読めなければ既定値を返す。初回の起動でファイルがないのは失敗ではない。
pub fn read_json<T: DeserializeOwned + Default>(dir: &Path, file_name: &'static str) -> T {
    let raw = match fs::read_to_string(dir.join(file_name)) {
        Ok(raw) => raw,
        Err(err) => {
            if err.kind() != ErrorKind::NotFound {
                log::error!("{file_name} を読めません: {}", err.kind());
            }
            return T::default();
        }
    };
    serde_json::from_str(&raw).unwrap_or_else(|err| {
        log::error!("{file_name} の形式が正しくありません: {:?}", err.classify());
        T::default()
    })
}

pub fn write_json<T: Serialize>(
    dir: &Path,
    file_name: &'static str,
    value: &T,
) -> Result<(), String> {
    let raw = serde_json::to_string_pretty(value).map_err(|err| err.to_string())?;
    fs::create_dir_all(dir)
        .and_then(|()| fs::write(dir.join(file_name), raw))
        .map_err(|err| {
            log::error!("{file_name} に書き込めません: {}", err.kind());
            err.to_string()
        })
}
