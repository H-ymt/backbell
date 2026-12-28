# Backlog OS Notify verification map

This directory is the maintained source for verifying the user-facing behavior of Backlog OS Notify. Read this index before driving the app, then use the matching feature file as the recipe.

## Baseline preconditions

- Build the debug binary with `pnpm tauri build --debug --no-bundle` if `src-tauri/target/debug/backlog-os-notify` is missing.
- Export a fresh `VERIFY_RUN_ID`, `VERIFY_STATE_DIR`, and `VERIFY_EVIDENCE_DIR`.
- Launch with `.cursor/skills/verify-backlog-os-notify/scripts/control-backlog-notify launch`.
- Run `control-backlog-notify doctor` and require `"ok": true`.
- Use only the dummy key `verify-dummy-key-not-real`.
- Never drive an instance that was not started by this verification run.

## Driving conventions

- Start every recipe from a freshly launched baseline unless its preconditions say otherwise.
- Prefer AT-SPI roles and accessible names over coordinates.
- Treat every command as literal.
- Run actions through `control-backlog-notify`.
- Restore a clean launch after a mutation that changes saved settings. Do not remove proof artifacts during cleanup.

## Proof and skip reporting

- Capture the user action and the resulting state, not only the final screen.
- UI proof includes an AT-SPI snapshot and a screenshot with `Backlog OS通知` visible.
- Mutation proof includes a second read of the resulting status or list.
- Record the feature ID and entry point used with every artifact.
- Report an unreachable path with the attempted command and the unmet precondition.
- Do not report a skipped entry point as verified through a different path.

## Feature entry contract

Each feature file starts with an H1 title and one paragraph describing the user-visible behavior. It then uses exactly four H2 sections in this order.

1. `Sub-features` lists short IDs with one line for each behavior.
2. `How to get to it (user POV)` lists every user entry point.
3. `Driving it with control-backlog-notify` starts with `Preconditions:` and uses labeled bullets that pair each user action with an exact command and observable result.
4. `Gotchas` lists traps that can waste or invalidate a verification run.

## Features

- [Settings and connection test](./settings-connection.md) covers host/key/interval editing, dummy-key connection test, and save.
- [Unread list](./unread-list.md) covers baseline polling, new unread appearance, and opening an item.
- [Error states](./error-states.md) covers missing API key and the visible status badge.
- [Tray resident window](./tray-resident.md) covers close-to-tray and reopening the settings window.
