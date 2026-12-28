---
name: verify-bling
description: Drive the Bling Tauri tray PoC the way a user does — launch the desktop window against a local read-only mock, exercise settings/connection/list behavior, and keep evidence after cleanup.
---

# Verify Bling

Use this skill when you need to prove the desktop settings window and polling PoC, not just that unit tests passed.

The primary surface is the Tauri window titled `Bling`. Secondary surfaces are the tray/menu-bar menu and OS notifications. This Linux environment can drive the window through AT-SPI. Tray click events are limited on Linux; prove tray presence separately and do not treat a missing tray click as a window failure.

Never type or store a real Backlog API key. The mock accepts any non-empty dummy value such as `verify-dummy-key-not-real`.

## Launch

Build once if the binary is missing:

```bash
pnpm install
pnpm tauri build --debug --no-bundle
```

Start an isolated instance (mock Backlog + app + empty data dir):

```bash
export VERIFY_RUN_ID="$(date +%Y%m%d-%H%M%S)"
export VERIFY_STATE_DIR="/tmp/bling-verify-$VERIFY_RUN_ID"
export VERIFY_EVIDENCE_DIR="/opt/cursor/artifacts/verify-bling/$VERIFY_RUN_ID"
.cursor/skills/verify-bling/scripts/control-bling launch
```

Ready means AT-SPI can see application `bling` and window `Bling`. The helper prints JSON with `ready: true`.

The helper sets:

- `BACKLOG_NOTIFY_DATA_DIR` to a disposable directory
- `BACKLOG_NOTIFY_API_BASE` to the local mock (`GET /api/v2/users/myself`, `GET /api/v2/notifications` only)

Do not drive a desktop instance you did not start. Two instances can run only if each has its own `VERIFY_RUN_ID`, data dir, and mock port.

Teardown is `cleanup` below. Launch does not reuse a previous data dir.

## Doctor

```bash
.cursor/skills/verify-bling/scripts/control-bling doctor
```

Read-only. Succeeds only when the recorded app PID and mock PID are alive, `GET /health` on the mock returns 200, AT-SPI sees the app, and the disposable data dir exists. If anything looks off, run doctor before driving.

## Drive

All interaction goes through the helper. It uses AT-SPI roles and accessible names from the real window.

```bash
# Fill the masked API key field with a dummy value
.cursor/skills/verify-bling/scripts/control-bling fill \
  --name "Backlog API キー" --value "verify-dummy-key-not-real" --password

# Click a named button
.cursor/skills/verify-bling/scripts/control-bling click --name "接続テスト"

# Wait until the accessibility tree contains text
.cursor/skills/verify-bling/scripts/control-bling wait-text --text "検証ユーザー"
```

Stable handles:

- entry `Backlog スペースホスト`
- password text `Backlog API キー`
- entry `ポーリング間隔（秒）`
- check box `初回起動時にテスト通知を出す`
- button `お知らせ`
- button `設定`
- push button `設定を保存`
- push button `接続テスト`
- push button `今すぐ確認`
- push button `一時停止` / `再開`
- toggle button `監視を一時停止` / `監視を再開`
- list `最近の未読お知らせ`

The settings form is on the `設定` view. Click that nav button before filling host, key, or interval. Header actions `今すぐ確認` and `一時停止` stay visible on both views.

Read `features/README.md` before driving a mapped feature. Drive the real window. Do not call Tauri commands from a test-only HTTP port; this app does not expose one.

## Evidence

Write proof under `$VERIFY_EVIDENCE_DIR` (default `/opt/cursor/artifacts/verify-bling/$VERIFY_RUN_ID`):

```bash
.cursor/skills/verify-bling/scripts/control-bling snapshot \
  --path "$VERIFY_EVIDENCE_DIR/tree.txt"
.cursor/skills/verify-bling/scripts/control-bling screenshot \
  --path "$VERIFY_EVIDENCE_DIR/window.png"
```

Proof standards:

- Capture the action and the resulting state, not only the last screen.
- Use the real settings window, not a browser pointed at Vite.
- The mock is allowed because production already isolates Backlog behind HTTP. Confirm the mock log has GET requests and no POST.
- Do not commit screenshots. Keep them as agent artifacts.
- Record the feature ID with the artifacts.

## Cleanup

```bash
.cursor/skills/verify-bling/scripts/control-bling cleanup
```

Kills only the PIDs recorded by this run. Removes scratch state and the disposable data dir. Leaves `$VERIFY_EVIDENCE_DIR` in place. After cleanup, confirm the evidence files still exist.

Never `killall bling`.

## Helpers

- `.cursor/skills/verify-bling/scripts/control-bling` — launch, doctor, fill, click, wait-text, snapshot, screenshot, cleanup
- `.cursor/skills/verify-bling/scripts/mock_backlog.py` — read-only mock started by `launch`

Both are executable. Invoke the control script with the subcommands above.

## Maintenance

When the window labels or flows change, update the feature map and this skill. Use `/maintain-verification-skill` for that loop.
