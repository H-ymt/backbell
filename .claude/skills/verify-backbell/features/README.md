# Backbell の検証マップ

利用者から見える機能ごとに、到達方法、操作、合格の条件をまとめる。画面の文言や流れを変えたら、該当するファイルも同じ変更で直す。

## 共通の前提

- `control-backbell launch` の直後から始める。設定を保存した後に別の手順へ移るときは、`cleanup` して起動し直す。
- `control-backbell doctor` が `"ok": true` を返す。
- 入口が複数ある機能は、すべての入口を試す。試せなかった入口は、実行したコマンドと理由を添えて未検証と報告する。

## 機能

- [設定と接続テスト](settings-connection.md)
- [未読一覧](unread-list.md)
- [あとで知らせる](remind-later.md)
- [エラー表示](error-states.md)
- [メニューバー常駐](tray-resident.md)
- [OS 通知](os-notification.md)

## 書式

各ファイルは、概要 1 段落に続けて `Sub-features`、`How to get to it (user POV)`、`Driving it with control-backbell`、`Gotchas` の順に書く。
