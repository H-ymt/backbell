# 設定と接続テスト

スペースホスト、API キー、確認間隔を入力し、Backlog に書き込まずに資格情報を確かめて保存する。

## Sub-features

- `settings-defaults`: 初期状態はホストが空、キーが「未設定」、間隔が 60。
- `settings-connect`: 接続テストで Backlog のユーザー名が出る。
- `settings-save`: ホストと間隔をファイルに、キーをキーチェーンに保存する。
- `settings-min-interval`: 15 秒未満の間隔は保存できない。

## How to get to it (user POV)

- サイドバーの「設定」
- メニューバーの「設定...」

## Driving it with control-backbell

```bash
control-backbell click "設定"
control-backbell capture settings-connection/before
control-backbell fill "Backlog スペースホスト" "example.backlog.jp"
control-backbell fill "Backlog API キー" "verify-dummy-key-not-real"
control-backbell click "接続テスト"
control-backbell wait-text "接続できました: 検証ユーザー (verify-user)"
control-backbell click "設定を保存"
control-backbell wait-text "保存済み（変更する場合のみ入力）"
control-backbell wait-text "次の新着から通知します（未読 1 件）"
control-backbell capture settings-connection/after
```

合格の条件:

- `/tmp/backbell-verify-<VERIFY_RUN_ID>/data/settings.json` にホストがあり、`verify-dummy-key-not-real` がない。
- `security find-generic-password -s io.github.h-ymt.backbell -a /tmp/backbell-verify-<VERIFY_RUN_ID>/data` が項目を返す。

## Gotchas

- 状態が更新されるたびに、画面は保存済みの設定で入力欄を上書きする。「今すぐ確認」とポーリングのたびに起こる。アプリの不具合で、ハーネスの問題ではない。入力から保存までを続けて実行し、`fill` が「入力が反映されない」で失敗したら入れ直す。
- キー欄が空のときは、接続テストも保存も保存済みのキーを使う。
