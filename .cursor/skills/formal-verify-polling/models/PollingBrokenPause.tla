------------------------- MODULE PollingBrokenPause -------------------------
(* Broken variant: automatic polling still starts while paused. *)
EXTENDS Polling

StartAutoPollBroken ==
  /\ phase \in {"idle", "error", "retry", "paused"}
  /\ Bump
  /\ IF ~apiKeySet
       THEN /\ phase' = "error"
            /\ lastError' = "missing_key"
            /\ lastBatch' = {}
            /\ UNCHANGED <<paused, apiKeySet, baselineDone, knownIds,
                           everNotified, prevEver, unread, hostToken,
                           baselineWasDone>>
       ELSE /\ phase' = "polling"
            /\ UNCHANGED <<paused, apiKeySet, baselineDone, knownIds,
                           everNotified, prevEver, lastBatch, unread,
                           lastError, hostToken, baselineWasDone>>

PausedHolds ==
  paused => phase \in {"paused", "polling", "stopped"}

NextBroken ==
  \/ SaveKey \/ ClearKey \/ ChangeHost \/ Pause \/ Resume
  \/ StartAutoPollBroken \/ PausedTick
  \/ \E fetched \in SUBSET Ids: PollSucceed(fetched)
  \/ \E err \in {"auth", "network", "rate"}: PollFail(err)
  \/ Retry \/ ManualCheck \/ Quit \/ Stopped \/ Capped

SpecBroken == Init /\ [][NextBroken]_vars
=============================================================================
