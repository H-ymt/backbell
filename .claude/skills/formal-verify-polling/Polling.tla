------------------------------ MODULE Polling ------------------------------
(* 確認処理 run_poll_cycle（src-tauri/src/lib.rs）が、同じお知らせを二度通知しないか。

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
  shown,      \* 検証用: id ごとの OS 通知の回数
  baseline    \* 検証用: 最初に保存されたベースラインに含まれていた id

vars == <<persisted, pc, dedup, pending, shown, baseline>>

(* DedupState の seen_ids: Option<BTreeSet<u64>>。recorded が FALSE なら None を表す。 *)
EmptyDedup == [seen_ids |-> {}, recorded |-> FALSE]

Init ==
  /\ persisted = EmptyDedup
  /\ pc = [c \in Cycles |-> "idle"]
  /\ dedup = [c \in Cycles |-> EmptyDedup]
  /\ pending = [c \in Cycles |-> {}]
  /\ shown = [i \in Ids |-> 0]
  /\ baseline = {}

(* 終わった呼び出しのローカル変数は消える。 *)
Finish(c) ==
  /\ pc' = [pc EXCEPT ![c] = "idle"]
  /\ dedup' = [dedup EXCEPT ![c] = EmptyDedup]
  /\ pending' = [pending EXCEPT ![c] = {}]

(* run_poll_cycle の最初のロック区間。spawn_poll_loop、check_now、
   spawn_manual_check（トレイの「今すぐ確認」、set_host、set_api_key）のどれからも始まる。
   PollControl.running のロックを最後まで持つので、進行中の呼び出しは 1 つだけ。 *)
Start(c) ==
  /\ pc[c] = "idle"
  /\ Fault = "overlap" \/ \A other \in Cycles: pc[other] = "idle"
  /\ pc' = [pc EXCEPT ![c] = "copy"]
  /\ UNCHANGED <<persisted, dedup, pending, shown, baseline>>

(* let mut dedup = { ... guard.persisted.dedup.clone() } *)
CopyDedup(c) ==
  /\ pc[c] = "copy"
  /\ dedup' = [dedup EXCEPT ![c] = persisted]
  /\ pc' = [pc EXCEPT ![c] = "fetch"]
  /\ UNCHANGED <<persisted, pending, shown, baseline>>

(* poll_once の成功: 応答を受け、ローカルの複製に DedupState::apply をかける。
   未読一覧は Ids の任意の部分集合とする。 *)
FetchOk(c, unread) ==
  /\ pc[c] = "fetch"
  /\ LET seen == dedup[c].seen_ids
         new == IF ~dedup[c].recorded
                  THEN IF Fault = "baselineCheckRemoved" THEN unread ELSE {}
                  ELSE IF Fault = "knownCheckRemoved" THEN unread ELSE unread \ seen
     IN /\ dedup' = [dedup EXCEPT ![c] =
                       [seen_ids |-> seen \cup unread, recorded |-> TRUE]]
        /\ pending' = [pending EXCEPT ![c] = new]
        /\ pc' = [pc EXCEPT ![c] =
                    IF Fault = "showBeforeStore" /\ new /= {} THEN "show" ELSE "store"]
  /\ UNCHANGED <<persisted, shown, baseline>>

(* poll_once の失敗: Err の分岐は persisted.dedup に触れない。 *)
FetchErr(c) ==
  /\ pc[c] = "fetch"
  /\ Finish(c)
  /\ UNCHANGED <<persisted, shown, baseline>>

(* Ok の分岐のロック区間: guard.persisted.dedup = dedup; save_persisted_state(...) *)
Store(c) ==
  /\ pc[c] = "store"
  /\ persisted' = dedup[c]
  /\ baseline' = IF persisted.recorded THEN baseline ELSE dedup[c].seen_ids
  /\ IF pending[c] = {}
       THEN Finish(c)
       ELSE /\ pc' = [pc EXCEPT ![c] = "show"]
            /\ UNCHANGED <<dedup, pending>>
  /\ UNCHANGED shown

(* for item in &outcome.new_notifications { ... .show() } の 1 回分。 *)
Show(c, id) ==
  /\ pc[c] = "show"
  /\ id \in pending[c]
  /\ shown' = [shown EXCEPT ![id] = @ + 1]
  /\ IF pending[c] /= {id}
       THEN /\ pending' = [pending EXCEPT ![c] = @ \ {id}]
            /\ UNCHANGED <<pc, dedup>>
       ELSE IF Fault = "showBeforeStore"
         THEN /\ pending' = [pending EXCEPT ![c] = {}]
              /\ pc' = [pc EXCEPT ![c] = "store"]
              /\ UNCHANGED dedup
         ELSE Finish(c)
  /\ UNCHANGED <<persisted, baseline>>

(* set_host が PollControl.running を持って設定を差し替える区間。進行中の確認とは重ならない。
   set_poll_interval は running を持たないが、スペースを変えないので persisted に触れない。
   スペースが同じなら persisted.dedup に触れない。スペースの切り替えは対象外とする。 *)
SaveSettings ==
  /\ \A c \in Cycles: pc[c] = "idle"
  /\ persisted' = IF Fault = "saveClearsSeenIds"
                    THEN [persisted EXCEPT !.seen_ids = {}]
                    ELSE persisted
  /\ UNCHANGED <<pc, dedup, pending, shown, baseline>>

(* 終了して起動し直す。進行中の呼び出しは消え、
   RuntimeState::new が state.json から persisted を読み戻す。 *)
Restart ==
  /\ pc' = [c \in Cycles |-> "idle"]
  /\ dedup' = [c \in Cycles |-> EmptyDedup]
  /\ pending' = [c \in Cycles |-> {}]
  /\ UNCHANGED <<persisted, shown, baseline>>

Next ==
  \/ \E c \in Cycles:
       \/ Start(c)
       \/ CopyDedup(c)
       \/ \E unread \in SUBSET Ids: FetchOk(c, unread)
       \/ FetchErr(c)
       \/ Store(c)
       \/ \E id \in Ids: Show(c, id)
  \/ SaveSettings
  \/ Restart

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
(* 同じお知らせの OS 通知は多くて 1 回。 *)
ShownAtMostOnce == \A id \in Ids: shown[id] <= 1

(* 最初のベースラインにあった未読は一度も通知しない。 *)
BaselineNeverShown == \A id \in baseline: shown[id] = 0

(* 性質ではない。通知に到達できることを、これが破れることで確かめる。 *)
NothingEverShown == \A id \in Ids: shown[id] = 0
=============================================================================
