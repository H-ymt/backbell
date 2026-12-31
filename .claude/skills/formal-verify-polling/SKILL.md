---
name: formal-verify-polling
description: Backbell が同じ Backlog お知らせを二度通知しないかを、TLA+ のモデル検査で全順序について調べる。run_poll_cycle、set_host、set_poll_interval、check_now、spawn_poll_loop、poll_once、spawn_show、open_item、mark_notification_read、open_click_target、mark_read、list_unread、remind_later、cancel_reminder、due_reminders、DedupState、state.json の読み書きを変えるとき、または確認の開始元を増やすときに使う。
---

# 重複通知の形式検証

**性質:** お知らせ 1 件の OS 通知は多くて 1 回で、最初のベースラインにあった未読は一度も通知しない。開いて既読にしたお知らせは、一覧から外れたあと戻らない。「あとで知らせる」の再通知は予約 1 回につき多くて 1 回で、アプリで既読にしたお知らせの予約は残らない。

**破れたときの害:** 同じお知らせが何度も鳴る、または初回起動で既存の未読が一斉に鳴り、利用者が通知を信用しなくなる。既読にしたお知らせが戻ると、未読件数も信用できなくなる。

テストは書いた順序しか調べない。この検査は、確認の開始、HTTP 応答、`state.json` への保存、通知、お知らせの既読化、再通知の予約と取り消し、設定保存、再起動が起こりうるすべての順序を調べる。

## 実行

```bash
.claude/skills/formal-verify-polling/run
```

1 分ほどで終わる。Java 11 以上、なければ起動中の Docker を使う。TLC 1.7.4 と Docker イメージはハッシュで固定していて、初回だけ取得する。ログは `~/.cache/backbell-formal-verify/out/` に出る。

| 終了コード | 意味 | 次にすること |
| --- | --- | --- |
| 0 | 記録どおり | なし |
| 1 | 検査結果が記録と違う | 「NG が出たとき」へ |
| 2 | 実行できない | 表示された理由を直す |
| 3 | 対象コードが同期コミットから変わった | 「対象コードを変えたとき」へ |

検査するのはモデルであり、Rust のコードを直接は読まない。終了コード 3 の間は、`OK` が並んでいても今のコードの保証にならない。

## 対象コード

同期コミット: `af99193`

`run` は次の範囲を同期コミットと作業ツリーで比べる。ここに差分がなければ、この検査をやり直す必要はない。

| `Polling.tla` のアクション | コード |
| --- | --- |
| `Start` | `src-tauri/src/lib.rs` `run_poll_cycle` の `PollControl.running` の取得と最初のロック区間。`running` は関数の終わりまで持つ。開始元は `spawn_poll_loop`、`check_now`、`spawn_manual_check`（`set_host`、`set_api_key`、`setup_tray` の `"check"`） |
| `CopyDedup` | `run_poll_cycle` の `guard.persisted.dedup.clone()` |
| `FetchOk` / `FetchErr` | `src-tauri/src/poller.rs` `poll_once` と、それを呼ぶ `poll_if_changed`（「変化なし」は `FetchErr` と同じく何も変えない）、その中の `src-tauri/src/dedup.rs` `DedupState::apply` |
| `Store` | `run_poll_cycle` の `Ok` 分岐のロック区間（`guard.persisted.dedup = dedup`、`save_persisted_state`、`src-tauri/src/poller.rs` `list_unread`、予約を見直す `due_reminders`）。再通知を `spawn_show` に渡すところまで含む |
| `Enqueue` | `run_poll_cycle` の `guard.due_notifications(...)`（`src-tauri/src/throttle.rs` `Throttle::admit`。超えた分をためる。既読と、オフにした担当者のお知らせは捨てる）と `spawn_show(...)`。送信を別のタスクに任せ、確認は先に終わる |
| `Show` | `spawn_show` のタスクが `os_notification::show` で送る 1 件分。`PollControl.running` を持たないので、次の確認のどの区間とも重なる |
| `ShowReminder` | `spawn_show` のタスクが送る再通知 1 件分 |
| `Reserve` | `remind_later` のロック区間 |
| `CancelReminder` | `cancel_reminder` のロック区間。画面での取り消しと、`open_and_mark_as_read` がブラウザで開いた直後 |
| `MarkAtServer` | `src-tauri/src/lib.rs` `mark_as_read` の POST が Backlog に届いた時点。`PollControl.running` を持たないので、確認のどの区間とも重なる。開始元は `open_notification`（一覧とモーダル）、`mark_notification_read`（モーダルの「既読にして次へ」）、`open_notification_by_id`（トレイ）、`open_click_target`（通知のクリック） |
| `MarkDone` | `open_item` と `mark_notification_read` の `mark_read(...)`。`read_ids` に足し、`recent` と予約から外す |
| `MarkResponseLost` | `open_item` と `mark_notification_read` の失敗のうち、Backlog では既読になっていた場合。`open_item` が `open_error` を書くほかは何も変えない |
| `SaveSettings` | `set_host` が `PollControl.running` を持つ区間と、その中の `src-tauri/src/poller.rs` `replace_settings`。スペースが同じなら `persisted.dedup` に触れない。`set_poll_interval` も `replace_settings` を呼ぶが、スペースを変えない |
| `Restart` | 終了と再起動。`RuntimeState::new` が `load_persisted_state` で読み戻す。`read_ids` と `recent` は空になる |

## 対象コードを変えたとき

1. 表示された差分を読み、対応するアクションを `Polling.tla` で同じ意味に書き換える。ロック区間が分かれたらアクションも分ける。`run_poll_cycle` の開始元や `persisted.dedup` を書く場所が増えたら、`Start` で表せるか確かめ、表せなければアクションを足す。
2. `run` を実行する。`NG` が出たら次の節へ進む。
3. 「故障を検出」の行がすべて `OK` のままか確かめる。`Fault` の分岐を消したり、性質を緩めたりして通さない。
4. コードとモデルをコミットする。モデルが新しいコードを表していると確認できたときだけ、続くコミットで「同期コミット」をそのコミットに進める。スカッシュマージで元のコミットが消える場合は、マージ後のコミットにする。

性質に影響しない変更（文言など）でも、差分を読んだうえで同期コミットを進める。

## NG が出たとき

ログの `State 1` から順に、変わった変数とアクション名を読み、上の表でコードの手順に置き換える。

- すべての手順がコードで起こりうるなら、本物の不具合である。性質もモデルも変えず、手順をコードの言葉で報告する。
- コードでは起こりえない手順があるなら、モデルの誤りである。その手順を妨げるコードの行を示せるときだけ、モデルを直す。
- `結果: TLC のエラー` なら、`Polling.tla` か設定の書き間違いである。
- 「モデルは通知に到達できる」が `NG` なら、通知が一度も起きないモデルになっていて、ほかの `OK` に意味がない。

## 範囲と前提

- お知らせの id は 3 種類、同時に進む確認は 2 つまで。順序の長さに上限はない。再通知の検査だけは、id を 2 種類、予約できる id をそのうち 1 種類、予約を 2 回までに絞る。
- 再通知の時刻はモデルに持たない。時刻どおりに出るか、スリープや一時停止の後に出るかは確かめない。
- 最新 100 件より古いお知らせは、Backlog 側で既読になっても分からないので、再通知しうる。
- 未読一覧は毎回、id の任意の組み合わせとする。ただし、要求を送る前に Backlog 側で既読だった id は含まない。Backlog に既読を未読へ戻す操作がなく、既読化に成功した後の要求には必ず既読と返ることを前提にしている。
- `state.json` への保存は成功し、途中で切れない。コードは `save_persisted_state` の失敗を無視するので、保存に失敗して再起動した場合は対象外である。
- 確かめるのは「二度鳴らない」だけである。新着を必ず通知することは確かめない。保存直後、`Throttle` がためている間、通知の許可に答える前に終了すると、その通知は出ない。
- 接続先スペースの切り替え、一時停止、画面とトレイの状態表示、OS が通知を実際に出すかどうかは対象外である。
