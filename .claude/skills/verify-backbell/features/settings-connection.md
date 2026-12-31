# 設定と接続テスト

スペースホスト、API キー、確認間隔を入力し、Backlog に書き込まずに資格情報を確かめる。入力欄は、Enter を押す、欄を離れる、画面を切り替える、ウィンドウを閉じる、のどれかで欄ごとに保存する。別アプリへ切り替えただけでは保存しない。

## Sub-features

- `settings-defaults`: 初期状態はホストが空、キーが「未設定」、間隔が 10。
- `settings-connect`: 接続テストで Backlog のユーザー名が出る。
- `settings-save`: ホストと間隔をファイルに、キーをキーチェーンに保存する。
- `settings-host-domain`: `backlog.jp`、`backlog.com`、`backlogtool.com` のスペース以外は保存せず、欄の横に理由を出す。
- `settings-min-interval`: 10 秒未満の間隔は保存せず、欄の横に理由を出す。
- `settings-presets`: 「10秒」「30秒」「1分」「3分」「5分」が間隔の欄を書き換え、すぐ保存する。
- `settings-key-page`: 「Backlog で API キーを発行」が、入力中のホストの発行ページをブラウザで開く。ホストが空なら入力を促す。
- `settings-appearance`: 「システム」「ライト」「ダーク」を選ぶと、すぐ画面の配色が変わり、再起動後も残る。
- `settings-notify-assigned`: 「担当者になったときに通知」を切り替える。初期状態はオン。[OS 通知](os-notification.md) の `notify-assigned` で確かめる。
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
control-backbell fill "確認間隔（秒）" "9"
control-backbell wait-text "10 秒以上の整数を入力してください"
control-backbell capture settings-connection/interval-9   # settings.json の間隔は 10 のまま
control-backbell click "5分"
control-backbell wait-text "value=300"
control-backbell wait-text "保存済み（変更する場合のみ入力）"
control-backbell wait-text "次の新着から通知します"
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

- キー欄が空のときは、接続テストは保存済みのキーを使い、保存は何もしない。
- 保存できたときの表示はない。失敗したときだけ欄の横に理由が出る。
- ホストを入れた後の「Backlog で API キーを発行」、自動起動の切り替え、「テスト通知を送る」は、利用者のブラウザ、ログイン項目、通知センターに実際に作用する。利用者の了解を得てから試す。
