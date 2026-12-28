# Tray resident window

Tray resident window lets a user close the settings window without quitting, then reopen it from the tray/menu-bar menu.

## Sub-features

- `tray-close-hides` hides the window on close and keeps the process alive.
- `tray-reopen` shows the window again from `お知らせを開く`.
- `tray-quit` exits from `終了`.

## How to get to it (user POV)

- Click the window close button.
- Open the tray/menu-bar icon menu.
- Choose `お知らせを開く`, `設定...`, or `終了`.

## Driving it with control-backlog-notify

Preconditions:

- `control-backlog-notify doctor` reports `"ok": true`.
- The window `Backlog OS通知` is visible.

- **Close window.** Use the window close control. On Linux, `xdotool search --name "Backlog OS通知" windowclose` is acceptable only as the user close action. Confirm the recorded app PID is still alive with `control-backlog-notify doctor`.
- **Reopen.** Choose `お知らせを開く` from the tray menu. Linux tray click events are unsupported by Tauri; if the menu cannot be opened programmatically, report this entry point as unverified on Linux and keep the process-alive proof from the close step.
- **Proof.** After close, doctor still reports the app PID alive. After a successful reopen, AT-SPI again sees `Backlog OS通知`.

## Gotchas

- Tauri documents that tray icon click events are not emitted on Linux. Menu access may require a desktop panel interaction that this harness does not automate.
- Cleanup must quit by recorded PID, not by assuming the close button exited the app.
- macOS and Windows tray/menu-bar behavior still needs a run on those targets.
