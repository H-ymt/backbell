----------------------- MODULE PollingBrokenSettings -----------------------
(* Broken variant: changing host clears knownIds but leaves baselineDone,
   so the next poll re-notifies already notified ids. *)
EXTENDS Polling

ChangeHostBroken ==
  /\ phase /= "stopped"
  /\ Bump
  /\ hostToken' = IF hostToken = 1 THEN 2 ELSE 1
  /\ knownIds' = {}
  /\ UNCHANGED <<phase, paused, apiKeySet, baselineDone, everNotified,
                 prevEver, lastBatch, unread, lastError, baselineWasDone>>

NextBroken ==
  \/ SaveKey \/ ClearKey \/ ChangeHostBroken \/ Pause \/ Resume
  \/ StartAutoPoll \/ PausedTick
  \/ \E fetched \in SUBSET Ids: PollSucceed(fetched)
  \/ \E err \in {"auth", "network", "rate"}: PollFail(err)
  \/ Retry \/ ManualCheck \/ Quit \/ Stopped \/ Capped

SpecBroken == Init /\ [][NextBroken]_vars
=============================================================================
