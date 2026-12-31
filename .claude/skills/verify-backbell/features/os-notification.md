# OS 通知

新着を macOS の通知で知らせる。1 件の通知を押すとそのお知らせの課題や PR が開き、まとめ通知を押すとお知らせ画面が開く。

## Sub-features

- `notify-front`: Backbell が前面にあるときも、バナーが出る。
- `notify-open-one`: 1 件の通知を押すと、一覧の「↗」を押したときと同じ URL が開き、Backlog でも既読になる。
- `notify-open-pr`: PR の通知は `PR #<番号>` と PR の件名を出し、押すとその PR が開く。
- `notify-open-summary`: 新着が 3 件以上のときのまとめ通知を押すと、お知らせ画面が開く。どのお知らせも既読にならない。
- `notify-throttle`: 続けて届いたとき、個別の通知は 1 分に 2 通まで。残りはため、1 分たった後の確認でまとめて出す。待つ間に既読になったものは出さない。
- `notify-assigned`: 設定の「担当者になったときに通知」がオフの間に、課題の担当者になっただけのお知らせは通知しない。一覧と未読の件数には出る。コメントが付いていれば通知する。オンに戻しても、オフの間に届いたものは通知しない。
- `notify-resident`: ウィンドウを閉じて常駐しているときも、押すと同じ動作をする。
- `notify-older`: 通知が複数残っているとき、押した通知のお知らせが開く。
- `notify-restarted`: アプリを起動し直す前に出た通知も、押すと同じ動作をする。

## How to get to it (user POV)

- 新着が見つかったときに出るバナー、または通知センターに残った通知
- 設定画面の「テスト通知を送る」。押すとお知らせ画面が開く

## Driving it with control-backbell

前提: [設定と接続テスト](settings-connection.md) の手順で保存まで終えていて、間隔は「5分」。利用者の通知センターとブラウザに実際に作用するので、利用者の了解を得てから行う。

バナーは約 5 秒で消える。消えた後は `notifications --toggle` で通知センターを開いてから操作する。

```bash
control-backbell click "今すぐ確認"
control-backbell capture-notification "PROJ-3" os-notification/front-one
sleep 60                                       # 1 分以内だと、次の新着はためられて出ない
control-backbell mock many
control-backbell click "今すぐ確認"
control-backbell capture-notification "新着お知らせ 4 件" os-notification/front-summary
sleep 60
control-backbell mock many-new
control-backbell click "今すぐ確認"
control-backbell capture-notification "MANY-1101" os-notification/front-newest
control-backbell close
control-backbell notifications --toggle
control-backbell click-notification "PROJ-3"             # 残っている中で一番古い通知
control-backbell notifications --toggle
control-backbell click-notification "新着お知らせ 4 件"
control-backbell capture os-notification/summary-opened  # お知らせ画面が開き、4 件とも残る
control-backbell restart
control-backbell notifications --toggle
control-backbell click-notification "MANY-1101"
control-backbell tray "お知らせを開く"
control-backbell capture os-notification/restarted       # MANY-1101 が消え、未読数が 3 になる
```

PR の通知は、モックを `pr` にして確かめる。新着は `PR #8`（課題付き）と `PR #7`（課題なし）の 2 件だけにする。`PROJ-3` をまだ取得していないと新着が 3 件になり、まとめ通知に変わる。`pr-no-url` では、リポジトリのない `PR #9` が 1 件増える。

```bash
sleep 60
control-backbell mock pr
control-backbell click "今すぐ確認"
control-backbell capture-notification "PR #8" os-notification/pr
control-backbell notifications --toggle
control-backbell click-notification "PR #8"    # https://example.backlog.jp/git/PROJ/sample-app/pullRequests/8
control-backbell notifications --toggle
control-backbell click-notification "PR #7"    # https://example.backlog.jp/git/PROJ/sample-app/pullRequests/7
sleep 60
control-backbell mock pr-no-url
control-backbell click "今すぐ確認"
control-backbell notifications --toggle
control-backbell click-notification "PR #9"    # https://example.backlog.jp/
```

`notify-throttle` は、間隔を「10秒」、モックを `many` にして保存まで終えてから確かめる。`stream` は 10 秒ごとに 1 件、合わせて 6 件を届ける。

```bash
control-backbell mock stream
sleep 45
control-backbell notifications --toggle    # STREAM-1 と STREAM-2 だけが出ている
control-backbell notifications --toggle
sleep 30
control-backbell notifications --toggle    # 「新着お知らせ 4 件」が 1 通増える
```

`notify-assigned` は、起動し直して保存まで終えてから確かめる。モックの `assigned` は選ぶたびに担当者になったお知らせを 1 件増やし、`assigned-comment` はコメントの付いたものを増やす。`ASSIGN-1` から順に番号が付く。

```bash
control-backbell click "お知らせ"
control-backbell click "今すぐ確認"                    # PROJ-3 を先に取得する
sleep 60
control-backbell mock assigned
control-backbell click "今すぐ確認"                    # ASSIGN-1 を通知する
control-backbell click "設定"
control-backbell click "担当者になったときに通知"        # オフ
control-backbell restart
control-backbell tray "設定..."
control-backbell capture os-notification/assigned-off  # スイッチはオフのまま
control-backbell click "お知らせ"
sleep 60
control-backbell mock assigned
control-backbell click "今すぐ確認"                    # ASSIGN-2 は一覧と未読の件数にだけ出る
control-backbell mock assigned-comment
control-backbell click "今すぐ確認"                    # ASSIGN-3 を通知する
control-backbell mock assigned                       # ASSIGN-4。まだ取得していない間にオンへ戻す
sleep 60
control-backbell click "設定"
control-backbell click "担当者になったときに通知"        # オン
control-backbell click "お知らせ"
control-backbell click "今すぐ確認"                    # ASSIGN-4 は一覧にだけ出る
control-backbell mock assigned
control-backbell click "今すぐ確認"                    # ASSIGN-5 を通知する
control-backbell capture os-notification/assigned-on
```

合格の条件:

- `notify-assigned` で通知したのは `ASSIGN-1`、`ASSIGN-3`、`ASSIGN-5` だけ。`ASSIGN-1` から `ASSIGN-5` のすべてが一覧に残り、POST はない。
- `restarted.mock.log` の POST は `12/markAsRead`、`1101/markAsRead` の順の 2 件だけ。
- ブラウザで `https://example.backlog.jp/view/PROJ-3` と `https://example.backlog.jp/view/MANY-1101` が開く。未ログインならログイン画面に移り、URL の `url=` に同じ行き先が入る。
- PR の通知の題名は `Backlog: PR #8（PRにコメント）`、本文は PR の件名、送信者、コメント。付いている課題 `PROJ-9` は出ない。

## Gotchas

- 通知の許可は `/Applications` の Backbell と共通。許可されていなければ「テスト通知を送る」が理由を出すので、利用者に頼む。
- 通知は Backbell の識別子ごとに並ぶ。利用者の Backbell が出した通知も `notifications` に出るので、検証用の課題キーか PR の番号で選ぶ。
- 利用者の Backbell も動いていると、通知を押したときに macOS がそちらを前面にすることがある。押した後にお知らせ画面が前面に来るかは、利用者に Backbell を終了してもらってから確かめる。
- 一度でもこの方式で通知を扱うと、macOS は、クリックに対応する前の Backbell の通知を受け付けなくなる。利用者の Backbell がその版なら、検証の前に伝える。
