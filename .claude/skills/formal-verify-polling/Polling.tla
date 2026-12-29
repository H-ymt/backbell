------------------------------ MODULE Polling ------------------------------
(* 確認処理 run_poll_cycle（src-tauri/src/lib.rs）が、同じお知らせを二度通知しないか。
   open_notification_by_id で既読にしたお知らせが、古い応答で一覧に戻らないか。

   アクション 1 つは、コードで途中に割り込まれない区間 1 つに対応する。
   区間の境目は state.lock().await の取得・解放と、HTTP 応答の待ちである。 *)
EXTENDS Naturals

CONSTANTS
  Ids,      \* お知らせの id
  Cycles,   \* 同時に進行しうる run_poll_cycle の呼び出し
  Fault     \* "none"、または検査が失敗できることを示すために入れる故障

VARIABLES
  persisted,  \* guard.persisted.dedup（state.json にも同じ内容が書かれる）
  pc,         \* 各呼び出しが次に実行する区間
  dedup,      \* 各呼び出しのローカル変数 dedup
  pending,    \* outcome.new_notifications のうち、まだ show() していない id
  readAtSend, \* 各確認の要求を送った時点で、Backlog 側で既読だった id
  unread,     \* outcome.unread の id
  serverRead, \* Backlog 側で既読の id
  marking,    \* 既読化が Backlog に届き、その応答をまだ処理していない id
  readIds,    \* guard.read_ids
  listed,     \* guard.recent の id
  shown,      \* 検証用: id ごとの OS 通知の回数
  baseline,   \* 検証用: 最初に保存されたベースラインに含まれていた id
  removed     \* 検証用: 既読にできて一覧から外した id

local == <<dedup, pending, readAtSend, unread>>
opening == <<serverRead, marking, readIds, listed, removed>>
vars == <<persisted, pc, local, opening, shown, baseline>>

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
  /\ shown = [i \in Ids |-> 0]
  /\ baseline = {}
  /\ removed = {}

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
  /\ UNCHANGED <<persisted, local, opening, shown, baseline>>

(* let mut dedup = { ... guard.persisted.dedup.clone() }
   この直後に要求を送る。応答は、送ってから届くまでのどこかの時点の状態なので、
   送る前に既読だった id は未読として含まない。送った後に既読にした id は含みうる。 *)
CopyDedup(c) ==
  /\ pc[c] = "copy"
  /\ dedup' = [dedup EXCEPT ![c] = persisted]
  /\ readAtSend' = [readAtSend EXCEPT ![c] = serverRead]
  /\ pc' = [pc EXCEPT ![c] = "fetch"]
  /\ UNCHANGED <<persisted, pending, unread, opening, shown, baseline>>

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
                    IF Fault = "showBeforeStore" /\ new /= {} THEN "show" ELSE "store"]
  /\ unread' = [unread EXCEPT ![c] = response]
  /\ readAtSend' = [readAtSend EXCEPT ![c] = {}]
  /\ UNCHANGED <<persisted, opening, shown, baseline>>

(* poll_once の失敗: Err の分岐は persisted.dedup に触れない。 *)
FetchErr(c) ==
  /\ pc[c] = "fetch"
  /\ Finish(c)
  /\ UNCHANGED <<persisted, opening, shown, baseline>>

(* Ok の分岐のロック区間: guard.persisted.dedup = dedup; save_persisted_state(...);
   guard.list_unread(...)。list_unread は read_ids にある id を除く。 *)
Store(c) ==
  /\ pc[c] = "store"
  /\ persisted' = dedup[c]
  /\ baseline' = IF persisted.recorded THEN baseline ELSE dedup[c].seen_ids
  /\ listed' = IF Fault = "readIdsIgnored" THEN unread[c] ELSE unread[c] \ readIds
  /\ IF pending[c] = {}
       THEN Finish(c)
       ELSE /\ pc' = [pc EXCEPT ![c] = "show"]
            /\ unread' = [unread EXCEPT ![c] = {}]
            /\ UNCHANGED <<dedup, pending, readAtSend>>
  /\ UNCHANGED <<serverRead, marking, readIds, removed, shown>>

(* for item in &outcome.new_notifications { ... .show() } の 1 回分。 *)
Show(c, id) ==
  /\ pc[c] = "show"
  /\ id \in pending[c]
  /\ shown' = [shown EXCEPT ![id] = @ + 1]
  /\ IF pending[c] /= {id}
       THEN /\ pending' = [pending EXCEPT ![c] = @ \ {id}]
            /\ UNCHANGED <<pc, dedup, readAtSend, unread>>
       ELSE IF Fault = "showBeforeStore"
         THEN /\ pending' = [pending EXCEPT ![c] = {}]
              /\ pc' = [pc EXCEPT ![c] = "store"]
              /\ UNCHANGED <<dedup, readAtSend, unread>>
         ELSE Finish(c)
  /\ UNCHANGED <<persisted, opening, baseline>>

(* open_notification_by_id の POST が Backlog に届き、既読になる。確認のどの区間とも重なる。
   開けるのは一度でも一覧に出た id だけで、その id は必ず persisted.dedup にある。
   POST を待つ間に一覧から消えていることもあるので、listed ではなく seen_ids で条件を付ける。 *)
MarkAtServer(id) ==
  /\ id \in persisted.seen_ids
  /\ id \notin marking
  /\ serverRead' = serverRead \cup {id}
  /\ marking' = marking \cup {id}
  /\ UNCHANGED <<persisted, pc, local, readIds, listed, removed, shown, baseline>>

(* 既読化の成功を受けた guard.mark_read(...) のロック区間。 *)
MarkDone(id) ==
  /\ id \in marking
  /\ marking' = marking \ {id}
  /\ readIds' = readIds \cup {id}
  /\ listed' = listed \ {id}
  /\ removed' = removed \cup {id}
  /\ UNCHANGED <<persisted, pc, local, serverRead, shown, baseline>>

(* Backlog では既読になったが、応答が届かず失敗として扱う。guard.open_error だけを書く。
   Backlog に届かなかった失敗は、ここにある変数を何も変えない。 *)
MarkResponseLost(id) ==
  /\ id \in marking
  /\ marking' = marking \ {id}
  /\ UNCHANGED <<persisted, pc, local, serverRead, readIds, listed, removed, shown, baseline>>

(* set_host が PollControl.running を持って設定を差し替える区間。進行中の確認とは重ならない。
   set_poll_interval は running を持たないが、スペースを変えないので persisted に触れない。
   スペースが同じなら persisted.dedup に触れない。スペースの切り替えは対象外とする。 *)
SaveSettings ==
  /\ \A c \in Cycles: pc[c] = "idle"
  /\ persisted' = IF Fault = "saveClearsSeenIds"
                    THEN [persisted EXCEPT !.seen_ids = {}]
                    ELSE persisted
  /\ UNCHANGED <<pc, local, opening, shown, baseline>>

(* 終了して起動し直す。進行中の呼び出しと、保存しない read_ids と recent は消え、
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
  /\ UNCHANGED <<persisted, serverRead, removed, shown, baseline>>

Next ==
  \/ \E c \in Cycles:
       \/ Start(c)
       \/ CopyDedup(c)
       \/ \E response \in SUBSET Ids: FetchOk(c, response)
       \/ FetchErr(c)
       \/ Store(c)
       \/ \E id \in Ids: Show(c, id)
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

(* 性質ではない。通知に到達できることを、これが破れることで確かめる。 *)
NothingEverShown == \A id \in Ids: shown[id] = 0

(* 性質ではない。既読化の成功に到達できることを、これが破れることで確かめる。 *)
NothingEverRemoved == removed = {}
=============================================================================
