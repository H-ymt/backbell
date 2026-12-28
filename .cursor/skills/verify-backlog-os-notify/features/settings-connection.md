# Settings and connection test

Settings and connection test lets a user enter a space host, a masked API key, and a polling interval, then confirm the credentials against Backlog without writing any Backlog data.

## Sub-features

- `settings-defaults` shows host `globetails.backlog.jp` and interval `60`.
- `settings-mask-key` keeps the API key in a password field.
- `settings-connect` runs 接続テスト and shows the Backlog user name or an error.
- `settings-save` persists host, key presence, and interval.

## How to get to it (user POV)

- Launch the app; the window opens on the `お知らせ` view.
- Choose the `設定` nav button.
- Choose `設定...` from the tray/menu-bar menu if the window is hidden.

## Driving it with control-backlog-notify

Preconditions:

- `control-backlog-notify doctor` reports `"ok": true`.
- The dummy key `verify-dummy-key-not-real` is not a real Backlog credential.
- Evidence directory `$VERIFY_EVIDENCE_DIR` exists.

- **Open settings.** Choose the `設定` nav button. Run `control-backlog-notify click --name "設定"`.
- **See defaults.** Snapshot the window. Run `control-backlog-notify snapshot --path "$VERIFY_EVIDENCE_DIR/settings-connection/before.tree.txt"` and `control-backlog-notify screenshot --path "$VERIFY_EVIDENCE_DIR/settings-connection/before.png"`. The tree contains `Backlog スペースホスト` and `Backlog API キー`.
- **Enter dummy key.** Fill the password field. Run `control-backlog-notify fill --name "Backlog API キー" --value "verify-dummy-key-not-real" --password`.
- **Test connection.** Choose `接続テスト`. Run `control-backlog-notify click --name "接続テスト"`. Then run `control-backlog-notify wait-text --text "検証ユーザー"`. The connection result names `検証ユーザー`.
- **Save settings.** Choose `設定を保存`. Run `control-backlog-notify click --name "設定を保存"`. The password placeholder later reads as saved. The sidebar monitor becomes `稼働中` after the follow-up poll.
- **Proof.** Capture the success state. Run `control-backlog-notify snapshot --path "$VERIFY_EVIDENCE_DIR/settings-connection/after.tree.txt"` and `control-backlog-notify screenshot --path "$VERIFY_EVIDENCE_DIR/settings-connection/after.png"`. Both artifacts identify `Backlog OS通知` and `検証ユーザー`.

## Gotchas

- A real Backlog API key must never be used. The mock accepts the dummy value only.
- 接続テスト uses the typed key if the password field is non-empty; an empty field reuses the saved key.
- Saving with an empty password field keeps the previously stored key.
- Settings pause is a toggle named `監視を一時停止` / `監視を再開`. Header `一時停止` / `再開` stays a separate button.
- The mock is read-only. A POST in the mock log is a failure.
