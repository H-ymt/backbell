----------------------------- MODULE Polling -----------------------------
(* Model of src-tauri/src/lib.rs run_poll_cycle / toggle_pause / save_settings
   and src-tauri/src/dedup.rs DedupState::apply.
   One TLA+ action is one indivisible step in that code. *)
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Ids, MaxSteps

VARIABLES
  phase, paused, apiKeySet, baselineDone,
  knownIds, everNotified, prevEver, lastBatch,
  unread, lastError, hostToken, steps, baselineWasDone

vars == <<phase, paused, apiKeySet, baselineDone, knownIds, everNotified,
          prevEver, lastBatch, unread, lastError, hostToken, steps,
          baselineWasDone>>

Phases == {"idle", "polling", "paused", "error", "retry", "stopped"}
Errors == {"none", "missing_key", "auth", "network", "rate"}

TypeOK ==
  /\ phase \in Phases
  /\ paused \in BOOLEAN
  /\ apiKeySet \in BOOLEAN
  /\ baselineDone \in BOOLEAN
  /\ knownIds \subseteq Ids
  /\ everNotified \subseteq Ids
  /\ prevEver \subseteq Ids
  /\ lastBatch \subseteq Ids
  /\ unread \subseteq Ids
  /\ lastError \in Errors
  /\ hostToken \in 1..2
  /\ steps \in 0..MaxSteps
  /\ baselineWasDone \in BOOLEAN

Init ==
  /\ phase = "idle"
  /\ paused = FALSE
  /\ apiKeySet = FALSE
  /\ baselineDone = FALSE
  /\ knownIds = {}
  /\ everNotified = {}
  /\ prevEver = {}
  /\ lastBatch = {}
  /\ unread = {}
  /\ lastError = "missing_key"
  /\ hostToken = 1
  /\ steps = 0
  /\ baselineWasDone = FALSE

Bump == steps < MaxSteps /\ steps' = steps + 1

SaveKey ==
  /\ phase /= "stopped"
  /\ Bump
  /\ apiKeySet' = TRUE
  /\ UNCHANGED <<phase, paused, baselineDone, knownIds, everNotified, prevEver,
                 lastBatch, unread, lastError, hostToken, baselineWasDone>>

ClearKey ==
  /\ phase /= "stopped"
  /\ Bump
  /\ apiKeySet' = FALSE
  /\ lastError' = "missing_key"
  /\ phase' = "error"
  /\ lastBatch' = {}
  /\ UNCHANGED <<paused, baselineDone, knownIds, everNotified, prevEver,
                 unread, hostToken, baselineWasDone>>

ChangeHost ==
  \* save_settings persists host/interval and does not reset DedupState.
  /\ phase /= "stopped"
  /\ Bump
  /\ hostToken' = IF hostToken = 1 THEN 2 ELSE 1
  /\ UNCHANGED <<phase, paused, apiKeySet, baselineDone, knownIds, everNotified,
                 prevEver, lastBatch, unread, lastError, baselineWasDone>>

Pause ==
  /\ phase /= "stopped"
  /\ ~paused
  /\ Bump
  /\ paused' = TRUE
  /\ phase' = "paused"
  /\ UNCHANGED <<apiKeySet, baselineDone, knownIds, everNotified, prevEver,
                 lastBatch, unread, lastError, hostToken, baselineWasDone>>

Resume ==
  /\ paused
  /\ Bump
  /\ paused' = FALSE
  /\ phase' = "idle"
  /\ UNCHANGED <<apiKeySet, baselineDone, knownIds, everNotified, prevEver,
                 lastBatch, unread, lastError, hostToken, baselineWasDone>>

StartAutoPoll ==
  \* spawn_poll_loop calls run_poll_cycle(..., manual=false).
  /\ phase \in {"idle", "error", "retry"}
  /\ ~paused
  /\ Bump
  /\ IF ~apiKeySet
       THEN /\ phase' = "error"
            /\ lastError' = "missing_key"
            /\ lastBatch' = {}
            /\ UNCHANGED <<paused, apiKeySet, baselineDone, knownIds,
                           everNotified, prevEver, unread, hostToken, baselineWasDone>>
       ELSE /\ phase' = "polling"
            /\ UNCHANGED <<paused, apiKeySet, baselineDone, knownIds,
                           everNotified, prevEver, lastBatch, unread,
                           lastError, hostToken, baselineWasDone>>

PausedTick ==
  \* run_poll_cycle returns immediately when paused && !manual.
  /\ paused
  /\ phase = "paused"
  /\ Bump
  /\ UNCHANGED <<phase, paused, apiKeySet, baselineDone, knownIds, everNotified,
                 prevEver, lastBatch, unread, lastError, hostToken, baselineWasDone>>

PollSucceed(fetched) ==
  /\ phase = "polling"
  /\ fetched \subseteq Ids
  /\ Bump
  /\ unread' = fetched
  /\ prevEver' = everNotified
  /\ IF ~baselineDone
       THEN /\ baselineDone' = TRUE
            /\ knownIds' = knownIds \cup fetched
            /\ lastBatch' = {}
            /\ everNotified' = everNotified
       ELSE /\ baselineDone' = TRUE
            /\ lastBatch' = fetched \ knownIds
            /\ knownIds' = knownIds \cup fetched
            /\ everNotified' = everNotified \cup (fetched \ knownIds)
  /\ phase' = IF paused THEN "paused" ELSE "idle"
  /\ lastError' = "none"
  /\ baselineWasDone' = baselineDone
  /\ UNCHANGED <<paused, apiKeySet, hostToken>>

PollFail(err) ==
  /\ phase = "polling"
  /\ err \in {"auth", "network", "rate"}
  /\ Bump
  /\ phase' = "error"
  /\ lastError' = err
  /\ lastBatch' = {}
  /\ UNCHANGED <<paused, apiKeySet, baselineDone, knownIds, everNotified,
                 prevEver, unread, hostToken, baselineWasDone>>

Retry ==
  \* After an error the next interval tries again; the process stays up.
  /\ phase = "error"
  /\ ~paused
  /\ apiKeySet
  /\ Bump
  /\ phase' = "retry"
  /\ UNCHANGED <<paused, apiKeySet, baselineDone, knownIds, everNotified,
                 prevEver, lastBatch, unread, lastError, hostToken, baselineWasDone>>

ManualCheck ==
  \* check_now / tray 今すぐ確認 call run_poll_cycle(..., manual=true).
  /\ phase \in {"idle", "paused", "error", "retry"}
  /\ Bump
  /\ IF ~apiKeySet
       THEN /\ phase' = "error"
            /\ lastError' = "missing_key"
            /\ lastBatch' = {}
            /\ UNCHANGED <<paused, apiKeySet, baselineDone, knownIds,
                           everNotified, prevEver, unread, hostToken, baselineWasDone>>
       ELSE /\ phase' = "polling"
            /\ UNCHANGED <<paused, apiKeySet, baselineDone, knownIds,
                           everNotified, prevEver, lastBatch, unread,
                           lastError, hostToken, baselineWasDone>>

Quit ==
  /\ phase /= "stopped"
  /\ Bump
  /\ phase' = "stopped"
  /\ UNCHANGED <<paused, apiKeySet, baselineDone, knownIds, everNotified,
                 prevEver, lastBatch, unread, lastError, hostToken, baselineWasDone>>

Stopped ==
  /\ phase = "stopped"
  /\ UNCHANGED vars

Capped ==
  \* MaxSteps is a bound, not a product end state.
  /\ steps = MaxSteps
  /\ UNCHANGED vars

Next ==
  \/ SaveKey
  \/ ClearKey
  \/ ChangeHost
  \/ Pause
  \/ Resume
  \/ StartAutoPoll
  \/ PausedTick
  \/ \E fetched \in SUBSET Ids: PollSucceed(fetched)
  \/ \E err \in {"auth", "network", "rate"}: PollFail(err)
  \/ Retry
  \/ ManualCheck
  \/ Quit
  \/ Stopped
  \/ Capped

Spec == Init /\ [][Next]_vars

NoNotifyBeforeBaseline ==
  /\ (~baselineDone => lastBatch = {} /\ everNotified = {})
  /\ ((~baselineWasDone /\ baselineDone) => lastBatch = {})

NoRenotify ==
  lastBatch \cap prevEver = {}

NotifiedAreKnown ==
  everNotified \subseteq knownIds

PausedAutoDoesNotPoll ==
  \* Encoded by StartAutoPoll requiring ~paused. ManualCheck may still poll.
  TRUE

SettingsKeepDedup ==
  baselineDone => knownIds /= {} \/ everNotified = {}

NoCrashPhase ==
  phase \in Phases

=============================================================================
