----------------------- MODULE PollingBrokenBaseline -----------------------
(* Broken variant: first successful poll notifies every unread id. *)
EXTENDS Polling

PollSucceedBroken(fetched) ==
  /\ phase = "polling"
  /\ fetched \subseteq Ids
  /\ Bump
  /\ unread' = fetched
  /\ prevEver' = everNotified
  /\ baselineDone' = TRUE
  /\ lastBatch' = fetched
  /\ knownIds' = knownIds \cup fetched
  /\ everNotified' = everNotified \cup fetched
  /\ phase' = IF paused THEN "paused" ELSE "idle"
  /\ lastError' = "none"
  /\ baselineWasDone' = baselineDone
  /\ UNCHANGED <<paused, apiKeySet, hostToken>>

NextBroken ==
  \/ SaveKey \/ ClearKey \/ ChangeHost \/ Pause \/ Resume
  \/ StartAutoPoll \/ PausedTick
  \/ \E fetched \in SUBSET Ids: PollSucceedBroken(fetched)
  \/ \E err \in {"auth", "network", "rate"}: PollFail(err)
  \/ Retry \/ ManualCheck \/ Quit \/ Stopped \/ Capped

SpecBroken == Init /\ [][NextBroken]_vars
=============================================================================
