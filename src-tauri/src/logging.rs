//! 不具合の調査に使うログ。利用者の手元のファイルだけに書く。
//!
//! API キー、スペースのホスト名、お知らせの内容は書かない。
//! エラーの文言にはこれらが入りうるので、`ApiError::log_label` などの決まった種類だけを書く。

use chrono::Local;
use log::LevelFilter;
use tauri::plugin::TauriPlugin;
use tauri::Wry;
use tauri_plugin_log::{Builder, RotationStrategy, Target, TargetKind};

const FILE_NAME: &str = "backbell";
const MAX_FILE_BYTES: u128 = 1_000_000;

pub fn plugin() -> TauriPlugin<Wry> {
    let file_name = Some(FILE_NAME.into());
    let target = match crate::settings::custom_data_dir() {
        Some(path) => TargetKind::Folder { path, file_name },
        None => TargetKind::LogDir { file_name },
    };
    Builder::new()
        .targets([Target::new(target)])
        // ライブラリのログには URL などが入りうるので、Backbell 自身のものだけを書く。
        .level(LevelFilter::Off)
        .level_for("backbell_lib", LevelFilter::Info)
        .max_file_size(MAX_FILE_BYTES)
        // 書き込み中のファイルは数に入らない。
        .rotation_strategy(RotationStrategy::KeepSome(1))
        .format(|out, message, record| {
            out.finish(format_args!(
                "{} {} {message}",
                Local::now().format("%Y-%m-%d %H:%M:%S%:z"),
                record.level(),
            ));
        })
        .build()
}
