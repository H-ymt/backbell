# Error states

Error states lets a user see why polling is not healthy: missing API key, auth failure, network failure, or rate limit. The app stays running.

## Sub-features

- `error-missing-key` shows `APIキーが設定されていません` on a fresh data dir.
- `error-auth` shows an authentication error after 401/403.
- `error-network` shows a network error when the mock is unreachable.
- `error-rate-limit` shows a rate-limit error after 429.

## How to get to it (user POV)

- Launch with no saved API key.
- Save a key, then let the next poll fail.
- Read the status section and the tray tooltip/label.

## Driving it with control-bling

Preconditions:

- Fresh launch with empty disposable data dir.
- `control-bling doctor` reports `"ok": true`.

- **Missing key.** Snapshot immediately after launch. The sidebar monitor and status line are visible without opening the settings view. Run `control-bling wait-text --text "APIキーが設定されていません"` and `control-bling screenshot --path "$VERIFY_EVIDENCE_DIR/error-states/missing-key.png"`. The status text is visible and the process is still running.
- **Proof.** Run `control-bling snapshot --path "$VERIFY_EVIDENCE_DIR/error-states/missing-key.tree.txt"`. The tree still contains `Bling`.

## Gotchas

- Auth, network, and rate-limit drives need mock responses other than the default helper. If those mock modes are not enabled, report the path as unverified rather than claiming success from the missing-key path.
- Error text must not include the API key or a query string.
