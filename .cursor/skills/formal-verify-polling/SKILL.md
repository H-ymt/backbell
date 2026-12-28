---
name: formal-verify-polling
description: Model-check Backlog OS Notify polling, pause, retry, baseline, dedup, and settings consistency with TLC. Use when changing run_poll_cycle, DedupState::apply, toggle_pause, or save_settings.
---

# Formal verify polling

Use this skill when a change touches notification polling state, pause/resume, retry after errors, first-run baseline, notification-id dedup, or settings save.

A test checks a few traces. This check asks TLC to explore every interleaving of the modeled steps up to `MaxSteps`.

## Property and harm

- If the first successful poll notifies existing unread items, the user gets a burst of OS notifications for mail they already had.
- If a known notification id is notified again, the same Backlog event alerts twice.
- If automatic polling continues while paused, the tray pause control does nothing.
- If saving settings clears known ids, old unread items look new and notify again.
- If an error leaves `phase` outside the modeled set, the UI/tray status is undefined.

## Tool

TLC (TLA+ Toolbox jar v1.7.4). Chosen because the risk is event order: pause vs poll, baseline vs later polls, settings save vs known ids. The model is small enough to check exhaustively under the bound.

## Coverage

Last confirmed against commit `994cdba` plus the follow-up UI/formal-verification commit on `cursor/backlog-os-notify-poc-2efa`. Move this sync commit forward only after you confirm the model still matches the code.

Covered code:

- `src-tauri/src/lib.rs`: `run_poll_cycle`, `toggle_pause`, `save_settings`, `spawn_poll_loop`, tray pause/check
- `src-tauri/src/dedup.rs`: `DedupState::apply`
- `src-tauri/src/poller.rs`: `poll_once`, `RuntimeState::new`

One TLA+ action is one of those steps:

| Action | Code |
| --- | --- |
| `StartAutoPoll` | `spawn_poll_loop` → `run_poll_cycle(..., false)` |
| `PausedTick` | `run_poll_cycle` returns when `paused && !manual` |
| `ManualCheck` | `check_now` / tray 今すぐ確認 → `run_poll_cycle(..., true)` |
| `PollSucceed` | `poll_once` + `DedupState::apply` + status ok |
| `PollFail` | `poll_once` error → `status_from_error` |
| `Retry` | next loop after error |
| `Pause` / `Resume` | `toggle_pause` |
| `SaveKey` / `ClearKey` / `ChangeHost` | `save_settings` |
| `Quit` | tray 終了 |

## Bounds and assumptions

- Notification ids are `{1,2,3}`.
- At most 8 steps.
- A poll result is an arbitrary subset of those ids (already-read filtering is outside the model).
- Host is a token `1..2`. Interval values are not modeled.
- OS notification delivery and browser open are out of scope.
- The model assumes `save_settings` does not reset `DedupState`, matching current code.

## Run

```bash
.cursor/skills/formal-verify-polling/scripts/run-formal-verify
```

The script downloads `tla2tools.jar` v1.7.4 to `/tmp/tla2tools.jar` if needed, checks the good model, then checks four broken variants that must fail. It then runs the covered `dedup` Rust tests.

Logs go to `/tmp/formal-verify-polling/`.

To read a TLC result as a state chart or shortest counterexample, use the pstack `/statechart` skill on `.cursor/skills/formal-verify-polling/models/Polling.tla` with `--config` pointing at the matching `.cfg`. Do not copy `/statechart` command lines from memory; read that skill.

## If it fails

1. Read the TLC counterexample in `/tmp/formal-verify-polling/Polling.out`.
2. Replay each action against the covered functions. If a step cannot happen in the code, the model drifted.
3. If every step can happen, it is a product bug. Do not weaken the invariant to make TLC pass.
4. After an intended behavior change, update the model from the code first, then rerun, then show the broken variants still fail.

## Broken variants

- `PollingBrokenBaseline` notifies on the first successful poll.
- `PollingBrokenDedup` notifies known ids again.
- `PollingBrokenPause` lets automatic polling start while paused.
- `PollingBrokenSettings` clears `knownIds` on host change.

## Out of scope

HTTP parsing, URL building, tray OS APIs, notification click callbacks, keychain storage, and UI layout.
