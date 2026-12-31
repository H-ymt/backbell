------------------------------ MODULE Polling ------------------------------
(* 確認処理 run_poll_cycle（src-tauri/src/lib.rs）が、同じお知らせを二度通知しないか。
   open_item で既読にしたお知らせが、古い応答で一覧に戻らないか。
   「あとで知らせる」の再通知が、予約 1 回につき 1 回を超えないか。

   アクション 1 つは、コードで途中に割り込まれない区間 1 つに対応する。
   区間の境目は state.lock().await の取得・解放と、HTTP 応答の待ちである。 *)
EXTENDS Naturals

CONSTANTS
  Ids,      \* お知らせの id
  RemindIds, \* そのうち「あとで知らせる」を予約しうる id。状態の数を抑えるために絞る
  Cycles,   \* 同時に進行しうる run_poll_cycle の呼び出し
  Fault     \* "none"、または検査が失敗できることを示すために入れる故障

VARIABLES
  persisted,  \* guard.persisted.dedup（state.json にも同じ内容が書かれる）
  pc,         \* 各呼び出しが次に実行する区間
  dedup,      \* 各呼び出しのローカル変数 dedup
  pending,    \* outcome.new_notifications のうち、まだ spawn_show に渡していない id
  readAtSend, \* 各確認の要求を送った時点で、Backlog 側で既読だった id
  unread,     \* outcome.unread の id
  serverRead, \* Backlog 側で既読の id
  marking,    \* 既読化が Backlog に届き、その応答をまだ処理していない id
  readIds,    \* guard.read_ids
  listed,     \* guard.recent の id
  queued,     \* Throttle がためているか spawn_show に渡し、まだ送っていない通知の id ごとの数
  shown,      \* 検証用: id ごとの OS 通知の回数
  baseline,   \* 検証用: 最初に保存されたベースラインに含まれていた id
  removed,    \* 検証用: 既読にできて一覧から外した id
  reserved,     \* guard.persisted.reminders の id（state.json にも同じ内容が書かれる）
  remindQueued, \* spawn_show に渡し、まだ送っていない再通知の id ごとの数
  reminded,     \* 検証用: id ごとの再通知の回数
  reservations  \* 検証用: id ごとの予約した回数。予約中に予約し直した分は数えない

local == <<dedup, pending, readAtSend, unread>>
opening == <<serverRead, marking, readIds, listed, removed>>
reminding == <<reserved, remindQueued, reminded, reservations>>
vars == <<persisted, pc, local, opening, queued, shown, baseline, reminding>>

(* DedupState の seen_ids: Option<BTreeSet<u64>>。recorded が FALSE なら None を表す。 *)
EmptyDedup == [seen_ids |-> {}, recorded |-> FALSE]

Init ==
  /\ persisted = EmptyDedup
  /\ pc = [c \in Cycles |-> "idle"]
  /\ dedup = [c \in Cycles |-> EmptyDedup]
  /\ pending = [c \in Cycles |-> {}]
  /\ readAtSend = [c \in Cycles |-> {}]
  /\ unread = [c \in Cycles |-> {}]
  /\ serverRead = {}
  /\ marking = {}
  /\ readIds = {}
  /\ listed = {}
  /\ queued = [i \in Ids |-> 0]
  /\ shown = [i \in Ids |-> 0]
  /\ baseline = {}
  /\ removed = {}
  /\ reserved = {}
  /\ remindQueued = [i \in Ids |-> 0]
  /\ reminded = [i \in Ids |-> 0]
  /\ reservations = [i \in Ids |-> 0]

(* 終わった呼び出しのローカル変数は消える。 *)
Finish(c) ==
  /\ pc' = [pc EXCEPT ![c] = "idle"]
  /\ dedup' = [dedup EXCEPT ![c] = EmptyDedup]
  /\ pending' = [pending EXCEPT ![c] = {}]
  /\ readAtSend' = [readAtSend EXCEPT ![c] = {}]
  /\ unread' = [unread EXCEPT ![c] = {}]

(* run_poll_cycle の最初のロック区間。spawn_poll_loop、check_now、
   spawn_manual_check（トレイの「今すぐ確認」、set_host、set_api_key）のどれからも始まる。
   PollControl.running のロックを最後まで持つので、進行中の呼び出しは 1 つだけ。 *)
Start(c) ==
  /\ pc[c] = "idle"
  /\ Fault = "overlap" \/ \A other \in Cycles: pc[other] = "idle"
  /\ pc' = [pc EXCEPT ![c] = "copy"]
  /\ UNCHANGED <<persisted, local, opening, queued, shown, baseline, reminding>>

(* let mut dedup = { ... guard.persisted.dedup.clone() }
   この直後に要求を送る。応答は、送ってから届くまでのどこかの時点の状態なので、
   送る前に既読だった id は未読として含まない。送った後に既読にした id は含みうる。 *)
CopyDedup(c) ==
  /\ pc[c] = "copy"
  /\ dedup' = [dedup EXCEPT ![c] = persisted]
  /\ readAtSend' = [readAtSend EXCEPT ![c] = serverRead]
  /\ pc' = [pc EXCEPT ![c] = "fetch"]
  /\ UNCHANGED <<persisted, pending, unread, opening, queued, shown, baseline, reminding>>

(* poll_once の成功: 応答を受け、ローカルの複製に DedupState::apply をかける。
   未読一覧は、要求を送る前に既読だった id を除く Ids の任意の部分集合とする。 *)
FetchOk(c, response) ==
  /\ pc[c] = "fetch"
  /\ response \cap readAtSend[c] = {}
  /\ LET seen == dedup[c].seen_ids
         new == IF ~dedup[c].recorded
                  THEN IF Fault = "baselineCheckRemoved" THEN response ELSE {}
                  ELSE IF Fault = "knownCheckRemoved" THEN response ELSE response \ seen
     IN /\ dedup' = [dedup EXCEPT ![c] =
                       [seen_ids |-> seen \cup response, recorded |-> TRUE]]
        /\ pending' = [pending EXCEPT ![c] = new]
        /\ pc' = [pc EXCEPT ![c] =
                    IF Fault = "showBeforeStore" /\ new /= {} THEN "enqueue" ELSE "store"]
  /\ unread' = [unread EXCEPT ![c] = response]
  /\ readAtSend' = [readAtSend EXCEPT ![c] = {}]
  /\ UNCHANGED <<persisted, opening, queued, shown, baseline, reminding>>

(* poll_once の失敗: Err の分岐は persisted.dedup に触れない。
   自動確認の poll_if_changed が「変化なし」を返したときも、persisted.dedup と一覧に触れず、通知も増やさない。
   ここにある変数の変化は失敗と同じになる。変化があれば、続けて FetchOk と同じ取得をする。 *)
FetchErr(c) ==
  /\ pc[c] = "fetch"
  /\ Finish(c)
  /\ UNCHANGED <<persisted, opening, queued, shown, baseline, reminding>>

(* Ok の分岐のロック区間: guard.persisted.dedup = dedup; save_persisted_state(...);
   guard.list_unread(...)。list_unread は read_ids にある id を除く。
   guard.due_reminders(...) は、既読と分かった予約と、時刻になった予約 due を取り除き、due を spawn_show に渡す。
   時刻はモデルに持たず、どの予約がいつ gone になってもよいとする。一時停止中は due が空になる。
   100 件より古いお知らせは既読か分からないので、Backlog 側で既読の id が due に入ることも許す。 *)
Store(c, gone, due) ==
  /\ pc[c] = "store"
  /\ persisted' = dedup[c]
  /\ baseline' = IF persisted.recorded THEN baseline ELSE dedup[c].seen_ids
  /\ listed' = IF Fault = "readIdsIgnored" THEN unread[c] ELSE unread[c] \ readIds
  /\ IF pending[c] = {}
       THEN Finish(c)
       ELSE /\ pc' = [pc EXCEPT ![c] = "enqueue"]
            /\ unread' = [unread EXCEPT ![c] = {}]
            /\ UNCHANGED <<dedup, pending, readAtSend>>
  /\ reserved' = IF Fault = "reminderKept" THEN reserved ELSE reserved \ gone
  /\ remindQueued' = [i \in Ids |-> IF i \in due THEN remindQueued[i] + 1 ELSE remindQueued[i]]
  /\ UNCHANGED <<serverRead, marking, readIds, removed, queued, shown, reminded, reservations>>

(* guard.due_notifications(...) と spawn_show(...)。Throttle は新着をすぐ返すか、ためて後の確認で返す。
   返した分は手元に残さないので、1 件は一度しか送信に回らない。ためた分をいつ返すかは Show の遅れで、
   既読になったか、担当者の通知がオフで捨てることは Show が起きないことで表す。送信は別のタスクに任せ、確認は先に終わる。
   コードでは due_notifications を Store と同じロック区間で呼ぶ。ここで分けても、起こりうる順序は減らない。 *)
Enqueue(c) ==
  /\ pc[c] = "enqueue"
  /\ queued' = [i \in Ids |-> IF i \in pending[c] THEN queued[i] + 1 ELSE queued[i]]
  /\ IF Fault = "showBeforeStore"
       THEN /\ pending' = [pending EXCEPT ![c] = {}]
            /\ pc' = [pc EXCEPT ![c] = "store"]
            /\ UNCHANGED <<dedup, readAtSend, unread>>
       ELSE Finish(c)
  /\ UNCHANGED <<persisted, opening, shown, baseline, reminding>>

(* spawn_show のタスクが os_notification::show で 1 件を送る。running のロックを持たないので、
   次の確認のどの区間とも重なる。 *)
Show(id) ==
  /\ queued[id] > 0
  /\ queued' = [queued EXCEPT ![id] = @ - 1]
  /\ shown' = [shown EXCEPT ![id] = @ + 1]
  /\ UNCHANGED <<persisted, pc, local, opening, baseline, reminding>>

(* spawn_show のタスクが再通知を 1 件送る。 *)
ShowReminder(id) ==
  /\ remindQueued[id] > 0
  /\ remindQueued' = [remindQueued EXCEPT ![id] = @ - 1]
  /\ reminded' = [reminded EXCEPT ![id] = @ + 1]
  /\ UNCHANGED <<persisted, pc, local, opening, queued, shown, baseline, reserved, reservations>>

(* remind_later のロック区間。一覧にある id だけを予約できる。確認のどの区間とも重なる。
   取り消した後の予約し直しまで調べるため、2 回まで予約する。 *)
Reserve(id) ==
  /\ id \in listed
  /\ id \notin reserved
  /\ reservations[id] < 2
  /\ reserved' = reserved \cup {id}
  /\ reservations' = [reservations EXCEPT ![id] = @ + 1]
  /\ UNCHANGED <<persisted, pc, local, opening, queued, shown, baseline, remindQueued, reminded>>

(* cancel_reminder のロック区間。画面での取り消しと、open_and_mark_as_read がブラウザで開いた直後。 *)
CancelReminder(id) ==
  /\ id \in reserved
  /\ reserved' = reserved \ {id}
  /\ UNCHANGED <<persisted, pc, local, opening, queued, shown, baseline, remindQueued, reminded, reservations>>

(* open_item の POST が Backlog に届き、既読になる。確認のどの区間とも重なる。
   開けるのは一覧に出た id と通知した id だけで、どちらも必ず persisted.dedup にある。
   通知のクリックは、アプリを起動し直した後にも届く。
   POST を待つ間に一覧から消えていることもあるので、listed ではなく seen_ids で条件を付ける。 *)
MarkAtServer(id) ==
  /\ id \in persisted.seen_ids
  /\ id \notin marking
  /\ serverRead' = serverRead \cup {id}
  /\ marking' = marking \cup {id}
  /\ UNCHANGED <<persisted, pc, local, readIds, listed, removed, queued, shown, baseline, reminding>>

(* 既読化の成功を受けた guard.mark_read(...) のロック区間。予約も取り消す。 *)
MarkDone(id) ==
  /\ id \in marking
  /\ marking' = marking \ {id}
  /\ readIds' = readIds \cup {id}
  /\ listed' = listed \ {id}
  /\ removed' = removed \cup {id}
  /\ reserved' = IF Fault = "readKeepsReminder" THEN reserved ELSE reserved \ {id}
  /\ UNCHANGED <<persisted, pc, local, serverRead, queued, shown, baseline, remindQueued, reminded, reservations>>

(* Backlog では既読になったが、応答が届かず失敗として扱う。guard.open_error だけを書く。
   Backlog に届かなかった失敗は、ここにある変数を何も変えない。 *)
MarkResponseLost(id) ==
  /\ id \in marking
  /\ marking' = marking \ {id}
  /\ UNCHANGED <<persisted, pc, local, serverRead, readIds, listed, removed, queued, shown, baseline, reminding>>

(* set_host が PollControl.running を持って設定を差し替える区間。進行中の確認とは重ならない。
   set_poll_interval は running を持たないが、スペースを変えないので persisted に触れない。
   スペースが同じなら persisted.dedup に触れない。スペースの切り替えは対象外とする。 *)
SaveSettings ==
  /\ \A c \in Cycles: pc[c] = "idle"
  /\ persisted' = IF Fault = "saveClearsSeenIds"
                    THEN [persisted EXCEPT !.seen_ids = {}]
                    ELSE persisted
  /\ UNCHANGED <<pc, local, opening, queued, shown, baseline, reminding>>

(* 終了して起動し直す。進行中の呼び出しと送信待ちの通知、保存しない read_ids と recent は消え、
   RuntimeState::new が state.json から persisted を読み戻す。 *)
Restart ==
  /\ pc' = [c \in Cycles |-> "idle"]
  /\ dedup' = [c \in Cycles |-> EmptyDedup]
  /\ pending' = [c \in Cycles |-> {}]
  /\ readAtSend' = [c \in Cycles |-> {}]
  /\ unread' = [c \in Cycles |-> {}]
  /\ marking' = {}
  /\ readIds' = {}
  /\ listed' = {}
  /\ queued' = [i \in Ids |-> 0]
  /\ remindQueued' = [i \in Ids |-> 0]
  /\ UNCHANGED <<persisted, serverRead, removed, shown, baseline, reserved, reminded, reservations>>

Next ==
  \/ \E c \in Cycles:
       \/ Start(c)
       \/ CopyDedup(c)
       \/ \E response \in SUBSET Ids: FetchOk(c, response)
       \/ FetchErr(c)
       \/ \E gone \in SUBSET reserved: \E due \in SUBSET gone: Store(c, gone, due)
       \/ Enqueue(c)
  \/ \E id \in Ids: Show(id)
  \/ \E id \in RemindIds: ShowReminder(id) \/ Reserve(id) \/ CancelReminder(id)
  \/ \E id \in Ids: MarkAtServer(id) \/ MarkDone(id) \/ MarkResponseLost(id)
  \/ SaveSettings
  \/ Restart

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
(* 同じお知らせの OS 通知は多くて 1 回。 *)
ShownAtMostOnce == \A id \in Ids: shown[id] <= 1

(* 最初のベースラインにあった未読は一度も通知しない。 *)
BaselineNeverShown == \A id \in baseline: shown[id] = 0

(* 既読にして一覧から外したお知らせは、再起動しても一覧に戻らない。 *)
ReadNeverListed == listed \cap removed = {}

(* 再通知は、送信待ちを含めて、予約 1 回につき多くて 1 回。 *)
RemindedAtMostOncePerReservation ==
  \A id \in Ids: reminded[id] + remindQueued[id] <= reservations[id]

(* アプリで既読にしたお知らせの予約は、再起動しても残らない。 *)
ReadNeverReserved == reserved \cap removed = {}

(* 性質ではない。通知に到達できることを、これが破れることで確かめる。 *)
NothingEverShown == \A id \in Ids: shown[id] = 0

(* 性質ではない。既読化の成功に到達できることを、これが破れることで確かめる。 *)
NothingEverRemoved == removed = {}

(* 性質ではない。再通知に到達できることを、これが破れることで確かめる。 *)
NothingEverReminded == \A id \in Ids: reminded[id] = 0
=============================================================================
