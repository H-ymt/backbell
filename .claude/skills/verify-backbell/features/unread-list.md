# 未読一覧

自分宛ての未読お知らせを一覧で見て、本文をモーダルで読む。課題や PR を既定のブラウザで開く。

## Sub-features

- `list-empty`: 確認が成功して未読がなければ「未読お知らせはありません。」と出る。API キーが未設定なら「接続を設定」ボタンが出る。
- `list-baseline`: 最初の取得では既存の未読を記録するだけで、通知しない。
- `list-new`: 次の取得で増えた未読が一覧に出て、OS 通知が出る。新着が 3 件以上なら 1 件にまとめ、続けて届いた分は 1 分ごとにまとめる。通知の表示とクリックは [OS 通知](os-notification.md) で確かめる。
- `list-count`: 未読数がサイドバーの「お知らせ」の横に出る。
- `list-read`: 行を選ぶと、本文の全文をモーダルで読める。開く、前後に移る、閉じるだけでは既読にならない。URL だけがリンクになる。
- `list-read-next`: 「既読にして次へ」で Backlog でも既読になり、次のお知らせに移る。最後の 1 件では閉じる。失敗したらモーダルに理由が出て、移らない。
- `list-read-stable`: モーダルを開いている間に確認が走っても、内容、順番、スクロール位置は変わらない。
- `list-open`: 行の「↗」かモーダルの「Backlogで開く」を押すと `https://<host>/view/<issueKey>` を開き、Backlog でも既読にして、行と未読数からすぐに外す。コメントのお知らせは `#comment-<id>` まで開く。
- `list-open-pr`: PR のお知らせは `PR #<番号>` と PR の件名で並び、「↗」を押すと `https://<host>/git/<projectKey>/<リポジトリ名>/pullRequests/<番号>` を開く。課題が付いた PR でも、課題ではなく PR を開く。リポジトリが分からなければスペースのトップを開く。
- `list-open-failed`: 既読にできなくても課題や PR は開く。行は残り、「〜を既読にできませんでした」と理由が出る。次にお知らせを開くか、そのお知らせが一覧から消えると、表示も消える。
- `list-open-race`: 開く前に始まった確認が古い応答を返しても、開いた行は戻らない。

## How to get to it (user POV)

- 起動直後の画面、またはサイドバーの「お知らせ」
- メニューバーの「お知らせを開く」
- 取得は「今すぐ確認」（画面上部とメニューバー）、設定の保存、監視の再開、または設定した間隔ごと
- ウィンドウで ⌘R は「今すぐ確認」、⌘1 は「お知らせ」、↑↓ は行の移動、Enter はモーダルを開く。モーダルでは ←→ で前後に移り、Esc で閉じる（ハーネスは ⌘ との組み合わせを送れないので、⌘R と ⌘1 は未検証と報告する）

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
control-backbell wait-text "新着なし"
```

モーダルは、ブラウザを開かずに確かめられる。

```bash
control-backbell mock long                         # 80 行を超える本文と URL を持つ LONG-1 が増える
control-backbell click "今すぐ確認"
control-backbell click "長いコメント"
control-backbell wait-text "1 / 3"
control-backbell key space                         # 本文をスクロールする
control-backbell capture unread-list/modal-scrolled
control-backbell mock long-new                     # 本文のない LONG-2 が先頭に増える
control-backbell tray "今すぐ確認"
control-backbell capture unread-list/modal-during-check   # 「1 / 3」とスクロール位置が変わらない
control-backbell key right
control-backbell wait-text "2 / 3"
control-backbell key escape
control-backbell focused                           # 最初に開いた LONG-1 の行。ウィンドウは隠れない
control-backbell mock mark-500
control-backbell key return
control-backbell click "既読にして次へ"
control-backbell wait-text "LONG-1 を既読にできませんでした: Backlog API エラー (HTTP 500)"
control-backbell mock long-new
control-backbell click "既読にして次へ"
control-backbell wait-text "3 / 4"
control-backbell capture unread-list/modal-read-next      # .mock.log の markAsRead は、押したお知らせの分だけ
```

「↗」で開く動作は、利用者の了解を得てから確かめる。`PROJ-1` は id 10、`PROJ-3` は id 12。

```bash
control-backbell mock mark-500
control-backbell click "PROJ-3 をBacklogで開く"
control-backbell wait-text "PROJ-3 を既読にできませんでした: Backlog API エラー (HTTP 500)"
control-backbell capture unread-list/open-failed    # PROJ-3 と未読数 2 が残る
control-backbell mock slow                          # 未読一覧を決めてから 8 秒遅れて返す
control-backbell click "今すぐ確認"
control-backbell click "PROJ-3 をBacklogで開く"
control-backbell capture unread-list/race-opened    # 「確認中」のまま PROJ-3 が消え、未読数が 1 になる
control-backbell wait-text "新着なし" --timeout 12
control-backbell capture unread-list/race-settled   # PROJ-3 は戻らない
control-backbell mock ok
control-backbell restart
control-backbell tray "お知らせを開く"
control-backbell wait-text "新着なし"
control-backbell capture unread-list/open-restarted # PROJ-3 は戻らない
```

`race-settled.mock.log` は `未読: [12, 10]`、`POST /api/v2/notifications/12/markAsRead`、`GET /api/v2/notifications` の順に並ぶ。この順でなければ、確認と既読化が重なっていないのでやり直す。

100 件までの未読と再起動後の記録を確かめるときは、続けて次を行う。

```bash
control-backbell mock many
control-backbell click "今すぐ確認"
control-backbell wait-text "新着 4 件を検知しました"
control-backbell capture unread-list/many
control-backbell restart
control-backbell tray "お知らせを開く"
control-backbell wait-text "新着なし"
control-backbell mock many-new
control-backbell click "今すぐ確認"
control-backbell wait-text "新着 1 件を検知しました"
control-backbell capture unread-list/many-new
```

`many` は 101 件を持ち、最新 100 件にある未読は `MANY-1100`、`1081`、`1080`、`1001` の 4 件。101 件目の `MANY-1000` は出ない。`many-new` は `MANY-1101` が増え、`MANY-1001` が 101 件目に下がって消える。

PR のお知らせを確かめるときは、モックを `pr` にする。未読の PR が 2 件増える。id 21 の `PR #8` には課題 `PROJ-9` が付いていて、id 20 の `PR #7` には付いていない。`pr-no-url` は、リポジトリのない id 22 の `PR #9` をさらに加える。「↗」を押す操作は、利用者の了解を得てから行う。

```bash
control-backbell mock pr
control-backbell click "今すぐ確認"
control-backbell wait-text "PR #8"
control-backbell capture unread-list/pr            # PR #8 と PR #7 が件名付きで並び、PROJ-9 は出ない
control-backbell click "PR #8 をBacklogで開く"      # https://example.backlog.jp/git/PROJ/sample-app/pullRequests/8
control-backbell click "PR #7 をBacklogで開く"      # https://example.backlog.jp/git/PROJ/sample-app/pullRequests/7
control-backbell mock pr-no-url
control-backbell click "今すぐ確認"
control-backbell wait-text "PR #9"
control-backbell click "PR #9 をBacklogで開く"      # https://example.backlog.jp/
control-backbell capture unread-list/pr-opened     # PR の行が 3 件とも消える
```

合格の条件:

- 行に課題キーか PR の番号、理由（「担当者に設定」など）、件名、送信者と本文、時刻が出る。
- 時刻は 7 日未満なら「3時間前」のような相対表記、それより前は現地の日時になる。`2026-01-01T00:00:00Z` のような生の時刻が出ない。
- 既読の `PROJ-2` が出ない。

## Gotchas

- モックは 2 回目の取得から `PROJ-3` を返す。間隔どおりの自動取得が先に走ると、「今すぐ確認」の結果は「新着なし」になる。
- 「↗」と「Backlogで開く」は `example.backlog.jp` を、本文のリンクは `example.com` を、利用者のブラウザで実際に開く。リンクは Tab で止まった状態の Enter でも開くので、`focused` で確かめてから押す。
- 課題キーは行と「↗」の両方の名前に入るので、`click "PROJ-3"` は 2 件一致で失敗する。行は件名、「↗」は「PROJ-3 をBacklogで開く」で指定する。
- 未読があると、サイドバーのボタン名は「お知らせ 2」のように件数が付く。`click "お知らせ"` は部分一致で通る。
- モックで作れないのは、キーを設定した状態の空の一覧、相対表記の時刻、`#comment-<id>` 付きの URL。未検証と報告する。
