# メニューバー常駐

ウィンドウを閉じても監視を続け、メニューバーから開き直す。

## Sub-features

- `tray-close-hides`: 閉じてもプロセスが残る。
- `tray-reopen`: 「お知らせを開く」と「設定...」が、それぞれの画面を開く。
- `tray-pause`: 「再開するまで」と「自動確認を再開」が画面の表示と揃う。
- `tray-snooze`: 30 分または 1 時間だけ止める。再開する時刻を画面とメニューバーに出し、時刻が来ると自動で再開する。
- `tray-recent`: 未読を新しい順に 5 件までメニューに出し、選ぶとブラウザで開き、Backlog でも既読にしてメニューと未読数から外す。既読にできなければ項目を残し、その下に理由を出す。未読数をアイコンの横に出す。
- `tray-quit`: 「終了」でプロセスが終わる。
- `launch-opened`: 利用者が開いたときは、設定が済んでいても「お知らせ」のウィンドウが出る。
- `launch-at-login`: ログイン時の自動起動（引数 `--autostart`）では、設定が済んでいればウィンドウを出さない。未設定なら出す。
- `launch-reopen`: 起動中に Finder や Spotlight から開き直すと、ウィンドウが前に出る。

## How to get to it (user POV)

- ウィンドウの閉じるボタン、または Esc（ハーネスにキー入力はないので未検証と報告する）
- メニューバーの Backbell アイコン
- 時間指定の停止は、「一時停止」の横の「時間指定で一時停止」からも選べる

## Driving it with control-backbell

前提: [設定と接続テスト](settings-connection.md) の手順で保存まで終えている。

```bash
control-backbell click "お知らせ"
control-backbell tray
control-backbell click "時間指定で一時停止"
control-backbell click "30分"
control-backbell wait-text "自動確認を一時停止しています（"
control-backbell capture tray-resident/snoozed
control-backbell tray                    # 「一時停止中（HH:MM まで）」と「自動確認を再開」が出る
control-backbell click "再開"
control-backbell wait-text "自動確認はオン"
control-backbell close
control-backbell capture tray-resident/closed   # 「表示中のウィンドウがない」で失敗する
control-backbell doctor
control-backbell tray "お知らせを開く"
control-backbell wait-text "PROJ-1"
control-backbell close
control-backbell tray "設定..."
control-backbell wait-text "Backlog スペースホスト"
control-backbell capture tray-resident/reopened
control-backbell tray "再開するまで"
control-backbell wait-text "自動確認を一時停止しています"
control-backbell capture tray-resident/paused
control-backbell tray "自動確認を再開"
control-backbell wait-text "自動確認はオン"
control-backbell tray "終了"
sleep 2
control-backbell doctor
```

起動のしかたによる違いは、設定を保存した状態から続けて確かめる。

```bash
control-backbell close
control-backbell reopen
control-backbell wait-text "PROJ-1"             # 開き直すとウィンドウが戻る
control-backbell restart
control-backbell capture tray-resident/at-login  # 「表示中のウィンドウがない」で失敗する
control-backbell restart --opened
control-backbell wait-text "PROJ-1"
control-backbell capture tray-resident/opened
```

合格の条件: 時間指定で止めている間は `state.json` の `pausedUntil` に時刻が入り、「再開するまで」では `null` になる。閉じた後の `doctor` は通り、「終了」の後の `doctor` は `appPid のプロセスがない` で失敗する。

## Gotchas

- 幅が足りないと、macOS がアイコンを「«」に畳む。`tray` は「«」を押して広げてから操作する。それでも「見えないので押せない」で失敗したら、整理アプリに隠されていないか利用者に確かめてもらう。
- アイコンは `AXPress` に反応しないので、`tray` は実際のクリックを送る。カーソルが一瞬動く。
- 利用者の Backbell のアイコンも並ぶことがある。`tray` は pid で見分ける。
- 閉じている間は画面の文字を読めない。`wait-text` と `capture` は開き直してから使う。
- メニューの `PROJ-1` などの項目を選ぶと、利用者のブラウザが `example.backlog.jp` を実際に開く。利用者の了解を得てから試す。
- 時刻が来たときの自動再開は 30 分以上かかり、再起動をまたいだ停止はデータを残して起動し直す手段がハーネスにない。確かめていなければ未検証と報告する。
- 引数を付けずに登録済みの自動起動を登録し直す処理は、配布版でしか動かず、利用者のログイン項目を書き換える。Windows と Linux で 2 つ目の起動を 1 つ目に渡す動作も、ハーネスでは確かめられない。どちらも未検証と報告する。
- 「終了」の後も `cleanup` を実行する。モックと検証用データが残っている。
