# 未読一覧

自分宛ての未読お知らせを一覧で見て、選んだ課題を既定のブラウザで開く。

## Sub-features

- `list-empty`: 未読がなければ「未読お知らせはありません。」と出る。API キーが未設定なら「接続を設定」ボタンが出る。
- `list-baseline`: 最初の取得では既存の未読を記録するだけで、通知しない。
- `list-new`: 次の取得で増えた未読が一覧に出て、OS 通知が 1 件出る。
- `list-open`: 行を選ぶと `https://<host>/view/<issueKey>` を開く。

## How to get to it (user POV)

- 起動直後の画面、またはサイドバーの「お知らせ」
- メニューバーの「お知らせを開く」
- 取得は「今すぐ確認」（画面上部とメニューバー）、または設定した間隔ごと

## Driving it with control-backbell

前提: [設定と接続テスト](settings-connection.md) の手順で保存まで終えている。

```bash
control-backbell click "お知らせ"
control-backbell wait-text "PROJ-1"
control-backbell capture unread-list/baseline
control-backbell click "今すぐ確認"
control-backbell wait-text "新着 1 件を検知しました"
control-backbell wait-text "PROJ-3"
control-backbell capture unread-list/new
control-backbell click "今すぐ確認"
control-backbell wait-text "新着なし（未読 2 件）"
```

合格の条件:

- 行に課題キー、件名、本文、現地時刻が出る。`2026-01-01T00:00:00Z` のような生の時刻が出ない。
- 既読の `PROJ-2` が出ない。

## Gotchas

- モックは 2 回目の取得から `PROJ-3` を返す。間隔どおりの自動取得が先に走ると、「今すぐ確認」の結果は「新着なし」になる。
- 行を選ぶと、利用者のブラウザが `example.backlog.jp` を実際に開く。`list-open` は利用者の了解を得てから `control-backbell click "PROJ-3"` で試す。
- OS 通知の表示は、このハーネスでは確かめられない。通知センターを目で見ていなければ未検証と報告する。
