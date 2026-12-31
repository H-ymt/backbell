# あとで知らせる

未読一覧のお知らせを、1時間後か明日の朝 9:00 にもう一度通知する。予約してもお知らせは未読のまま残る。

## Sub-features

- `remind-reserve`: 時計のボタンから「1時間後」か「明日の朝（9:00）」を選ぶと、「明日 9:00 に通知します」と「元に戻す」が約 10 秒出て、行に時刻が出る。
- `remind-cancel`: 「元に戻す」か行の時刻を押すと、予約が消えて時計のボタンに戻る。
- `remind-once`: 時刻になると、最初と同じ文面の通知が 1 回だけ出る。押したときの動作は [OS 通知](os-notification.md) と同じ。
- `remind-late`: 時刻に終了していたら次の起動時、一時停止していたら再開時、スリープしていたら解除後に 1 回だけ出る。通信エラーなら、次に確認が成功したときに出る。
- `remind-read`: 時刻の前にアプリで開くか既読にする、または Backlog で既読にすると、再通知しない。

## How to get to it (user POV)

- 未読一覧の行の時計のボタン。メニューでは ↑↓ で選び、Enter で決め、Esc で閉じる。

## Driving it with control-backbell

前提: [設定と接続テスト](settings-connection.md) の手順で保存まで終え、「今すぐ確認」で `PROJ-3` が出ている。

```bash
control-backbell click "PROJ-3 をあとで知らせる"
control-backbell click "明日の朝"
control-backbell wait-text "明日 9:00 に通知します"
control-backbell capture remind-later/reserved
control-backbell click "元に戻す"
control-backbell wait-text "PROJ-3 をあとで知らせる"
control-backbell click "PROJ-3 をあとで知らせる"
control-backbell click "1時間後"
```

時刻を待つ代わりに、`/tmp/backbell-verify-<VERIFY_RUN_ID>/data/state.json` の `reminders[].at`（UNIX 秒）を書き換え、すぐに `restart` する。過去の時刻なら起動時、数十秒後ならその時刻に通知が出る。

```bash
control-backbell restart
control-backbell capture-notification "PROJ-3" remind-later/reminded
```

一時停止中は、時刻を過ぎて「今すぐ確認」を押しても出ず、「再開」で出る。Backlog 側の既読は、モックの `POST /api/v2/notifications/12/markAsRead?apiKey=verify-dummy-key-not-real` で作る。ポートは `/tmp/backbell-verify-<VERIFY_RUN_ID>/run.json` の `mockPort`。

合格の条件:

- `backbell.log` の「1 件を再通知（ID: 12）」が予約 1 回につき 1 行で、続けて確認しても増えない。
- 予約、取り消し、再通知の後の `.mock.log` に `markAsRead` がない。
- 再通知か取り消しの後、`state.json` の `reminders` が空になる。

## Gotchas

- 時計のボタンの名前には課題キーが入るので、行は件名で指定する。
- スリープからの復帰はハーネスで作れない。未検証と報告する。
