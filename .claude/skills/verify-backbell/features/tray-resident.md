# メニューバー常駐

ウィンドウを閉じても監視を続け、メニューバーから開き直す。

## Sub-features

- `tray-close-hides`: 閉じてもプロセスが残る。
- `tray-reopen`: 「お知らせを開く」と「設定...」が、それぞれの画面を開く。
- `tray-pause`: 「一時停止」と「再開」が画面の表示と揃う。
- `tray-quit`: 「終了」でプロセスが終わる。

## How to get to it (user POV)

- ウィンドウの閉じるボタン
- メニューバーの Backbell アイコン

## Driving it with control-backbell

```bash
control-backbell tray
control-backbell close
control-backbell doctor
control-backbell tray "設定..."
control-backbell wait-text "Backlog スペースホスト"
control-backbell capture tray-resident/reopened
control-backbell tray "一時停止"
control-backbell wait-text "自動確認を一時停止しています"
control-backbell capture tray-resident/paused
control-backbell tray "再開"
control-backbell tray "終了"
control-backbell doctor
```

合格の条件: 閉じた後の `doctor` は通り、「終了」の後の `doctor` は `appPid のプロセスがない` で失敗する。

## Gotchas

- 幅が足りないと、macOS がアイコンを「«」に畳む。`tray` は「«」を押して広げてから操作する。それでも「見えないので押せない」で失敗したら、整理アプリに隠されていないか利用者に確かめてもらう。
- アイコンは `AXPress` に反応しないので、`tray` は実際のクリックを送る。カーソルが一瞬動く。
- 利用者の Backbell のアイコンも並ぶことがある。`tray` は pid で見分ける。
- 閉じている間は画面の文字を読めない。`wait-text` と `capture` は開き直してから使う。
- 「終了」の後も `cleanup` を実行する。モックと検証用データが残っている。
