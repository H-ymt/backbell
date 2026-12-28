# 設定と接続テスト

スペースホスト、API キー、確認間隔を入力し、Backlog に書き込まずに資格情報を確かめて保存する。

## Sub-features

- `settings-defaults`: 初期状態はホストが空、キーが「未設定」、間隔が 60。
- `settings-connect`: 接続テストで Backlog のユーザー名が出る。
- `settings-save`: ホストと間隔をファイルに、キーをキーチェーンに保存する。
- `settings-min-interval`: 15 秒未満の間隔は保存できない。
- `settings-presets`: 「30秒」「1分」「3分」「5分」が間隔の欄を書き換える。保存するまで反映しない。
- `settings-key-page`: 「Backlog で API キーを発行」が、入力中のホストの発行ページをブラウザで開く。ホストが空なら入力を促す。
- `settings-appearance`: 「システム」「ライト」「ダーク」を選ぶと、保存ボタンを押さなくても画面の配色が変わり、再起動後も残る。
- `settings-autostart`: 「OS ログイン時に自動起動」を切り替える。
- `settings-test-notification`: 「テスト通知を送る」が OS 通知を 1 件出す。
- `settings-update`: 「更新を確認」が新しい版の有無を出す。

## How to get to it (user POV)

- サイドバーの「設定」
- メニューバーの「設定...」
- API キーが未設定のときの「接続を設定」、認証エラーのときの「設定を開く」
- ウィンドウで ⌘, または ⌘2（ハーネスにキー入力はないので未検証と報告する）

## Driving it with control-backbell

```bash
control-backbell click "設定"
control-backbell capture settings-connection/before
control-backbell click "Backlog で API キーを発行"      # ホストが空の間だけ押す
control-backbell wait-text "先に Backlog スペースホストを入力してください"
control-backbell fill "Backlog スペースホスト" "example.backlog.jp"
control-backbell fill "Backlog API キー" "verify-dummy-key-not-real"
control-backbell click "接続テスト"
control-backbell wait-text "接続できました: 検証ユーザー (verify-user)"
control-backbell fill "確認間隔（秒）" "14"
control-backbell click "設定を保存"
control-backbell capture settings-connection/interval-14   # 入力欄に警告が出て、settings.json ができない
control-backbell click "5分"
control-backbell wait-text "value=300"
control-backbell click "設定を保存"
control-backbell wait-text "設定を保存しました"
control-backbell wait-text "保存済み（変更する場合のみ入力）"
control-backbell wait-text "次の新着から通知します（未読 1 件）"
control-backbell capture settings-connection/after
control-backbell click "ライト"
control-backbell capture settings-connection/light
control-backbell click "ダーク"
control-backbell capture settings-connection/dark
```

合格の条件:

- `light.png` と `dark.png` で画面全体の配色が変わり、`settings.json` の `appearance` が `dark` で、ホストと間隔が残っている。
- `/tmp/backbell-verify-<VERIFY_RUN_ID>/data/settings.json` にホストと `300` があり、`verify-dummy-key-not-real` がない。
- `security find-generic-password -s io.github.h-ymt.backbell -a /tmp/backbell-verify-<VERIFY_RUN_ID>/data` が項目を返す。

## Gotchas

- キー欄が空のときは、接続テストも保存も保存済みのキーを使う。
- 「設定を保存しました」は 4 秒で消える。
- ホストを入れた後の「Backlog で API キーを発行」、自動起動の切り替え、「テスト通知を送る」は、利用者のブラウザ、ログイン項目、通知センターに実際に作用する。利用者の了解を得てから試す。
