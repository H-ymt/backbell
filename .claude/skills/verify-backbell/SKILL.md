---
name: verify-backbell
description: macOS で Backbell の実アプリを起動し、ウィンドウとメニューバーを利用者と同じ経路で操作して、画面の証拠を残す。設定、接続テスト、お知らせ一覧、エラー表示、常駐の挙動を変えたとき、または実画面で動作を確かめたいときに使う。
---

# Backbell の実機検証

操作対象は Tauri のウィンドウ `Backbell`、メニューバーのメニュー、Backbell が出した macOS の通知。Backlog はローカルモックに差し替える。対応は macOS だけで、Windows と Linux は操作できない。

本物の API キーは使わない。モックは空でない値なら何でも受け付けるので `verify-dummy-key-not-real` を入れる。

以下の `control-backbell` は `.claude/skills/verify-backbell/scripts/control-backbell` を指す。

## 権限

エージェントを動かしているアプリ（ターミナル、T3 Code など）に、「システム設定 > プライバシーとセキュリティ」で次を許可する。許可できるのは利用者だけなので、足りなければ頼む。

- アクセシビリティ: 操作と画面の文字の取得に必須
- 画面収録: スクリーンショットに必要。許可後にアプリの再起動が要る

## Launch

```bash
pnpm install
control-backbell build
control-backbell launch
```

配布版と同じ `.app` の形で、接続先をモックへ差し替える feature `api-base-override` を付けてビルドする。配布版はこの差し替えを受け付けない。`.app` から起動しないと、macOS は通知を出さない。ビルド先は `src-tauri/target/verify`。通常の `src-tauri/target/debug/backbell` は `cargo test` などが画面の空なバイナリで上書きするので使わない。Rust 1.97 以上が要る。既定の toolchain が古い場合は、入っている新しいものを `RUSTUP_TOOLCHAIN=<version>` で指定する。

`{"ready": true, ...}` が出たら操作できる。空のデータディレクトリで始まり、起動直後の確認が画面に出るまで待つ。ソースがバイナリより新しいと起動を断る。

2 つ同時に動かすときは `VERIFY_RUN_ID=<名前>` をすべてのコマンドに付ける。データ、ポート、キーチェーンの項目が分かれる。自分で起動していない Backbell は操作しない。

モックに差し替わるのは Backlog だけで、自動更新の確認は `tauri.conf.json` の `updater` が指す本物の配布元に届く。「更新して再起動」はバイナリを入れ替えるので押さない。

## Doctor

```bash
control-backbell doctor
```

読み取りだけを行う。プロセスが自分のものか、バイナリが最新か、モックが応答するか、権限があるかを調べ、問題があれば終了コード 1 で一覧を出す。様子がおかしいときは最初に実行する。

## Drive

```bash
control-backbell click "設定"                        # ボタン、チェックボックス
control-backbell fill "Backlog スペースホスト" "example.backlog.jp"
control-backbell wait-text "検証ユーザー" --timeout 8  # 画面に文字が出るまで待つ
control-backbell key escape                         # キーを 1 回押す。escape / return / space / tab / left / right / up / down
control-backbell focused                            # フォーカスのある要素を出す
control-backbell close                              # ウィンドウの閉じるボタン
control-backbell tray                               # メニューバーの項目を一覧
control-backbell tray "お知らせを開く"                # メニューバーの項目を選ぶ
control-backbell notifications --toggle             # 通知センターを開閉し、出ている Backbell の通知を一覧
control-backbell click-notification "PROJ-3"         # その文字を含む通知を押す。重なっていれば広げる
control-backbell capture-notification "PROJ-3" <名前>  # その通知の範囲だけを撮る
control-backbell mock 429                           # 以後の API 応答を ok / slow / mark-500 / many / many-new / stream / pr / pr-no-url / long / long-new / assigned / assigned-comment / 401 / 429 / drop に変える
control-backbell restart                            # データを残し、ログイン時の自動起動と同じ形で起動し直す（ウィンドウは tray で開く）
control-backbell restart --opened                   # データを残し、利用者が開いたときと同じ形で起動し直す（ウィンドウが出る）
control-backbell reopen                             # 起動中のアプリを Finder から開き直したときのイベントを送る
```

名前は画面の表示と同じ文字列で指定する。完全一致を優先し、なければ部分一致で探す。1 件に決まらなければ操作せず、候補を出して失敗する。

機能ごとの手順は [features/README.md](features/README.md) にある。

## Evidence

```bash
control-backbell capture settings-connection/after
```

`~/.cache/backbell-verify/<日時>-<VERIFY_RUN_ID>/` に、画面の文字（`.tree.txt`）、スクリーンショット（`.png`）、モックが受けたリクエスト（`.mock.log`）を保存する。場所は `launch` と `doctor` の `evidence` に出る。リポジトリには入れない。

- 操作の前と後の両方を残す。
- 画面だけでなく副作用も確かめる。設定なら `/tmp/backbell-verify-<VERIFY_RUN_ID>/data/` の `settings.json` と `state.json` を読む。
- `.mock.log` に GET 以外があれば、開いたお知らせの `POST /api/v2/notifications/<id>/markAsRead` だけか確かめる。ほかの書き込みや、開いていない id があれば失敗とする。
- Vite をブラウザで開いた画面は証拠にならない。

## Cleanup

```bash
control-backbell cleanup
```

途中で失敗したときも必ず実行する。起動したプロセスだけを止め、`/tmp/backbell-verify-<VERIFY_RUN_ID>/` と、この検証が作ったキーチェーンの項目を消す。証拠は残る。`killall backbell` は利用者の Backbell も止めるので使わない。
