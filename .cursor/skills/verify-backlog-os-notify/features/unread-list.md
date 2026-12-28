# Unread list

Unread list lets a user see recent unread Backlog notifications and open the matching issue in the default browser.

## Sub-features

- `list-baseline` records existing unread items on first poll without treating them as a burst of new alerts.
- `list-new` shows a later unread item after the next poll.
- `list-open` opens `https://<host>/view/<issueKey>` when the row is clicked.
- `list-empty` shows `未読お知らせはありません。` when there is nothing unread.

## How to get to it (user POV)

- Open the window and stay on the `お知らせ` tab to see `最近の未読お知らせ`.
- Choose `今すぐ確認` in the header to poll immediately.
- Click a row in the list. The row shows an issue-key pill and an `開く` hint.

## Driving it with control-backlog-notify

Preconditions:

- Settings have been saved with the dummy key. Open the `設定` tab first if the key still needs to be typed.
- `control-backlog-notify doctor` reports `"ok": true`.
- The mock returns baseline unread `PROJ-1` on the first notifications GET and adds `PROJ-3` later.

- **Poll now.** Choose `今すぐ確認`. Run `control-backlog-notify click --name "今すぐ確認"`.
- **See unread rows.** Choose the `お知らせ` tab if it is not already selected. Run `control-backlog-notify click --name "お知らせ"`. Wait for issue keys. Run `control-backlog-notify wait-text --text "PROJ-1" --timeout 12`. After a later poll, `PROJ-3` appears.
- **Open a row.** Click the `PROJ-3` row button if it is exposed as a push button named with the issue key. If AT-SPI does not expose the row name, record that limitation in Gotchas rather than clicking by coordinates.
- **Proof.** Run `control-backlog-notify snapshot --path "$VERIFY_EVIDENCE_DIR/unread-list/after.tree.txt"` and `control-backlog-notify screenshot --path "$VERIFY_EVIDENCE_DIR/unread-list/after.png"`. The artifacts show the unread list region.

## Gotchas

- The first successful poll is a baseline: existing unread IDs are stored and are not treated as brand-new alerts.
- Read notifications (`alreadyRead: true`) stay out of the unread list.
- The unread list is on the `お知らせ` tab. A hidden tab is omitted from the AT-SPI tree, so `PROJ-1` will not appear while `設定` is selected.
- Opening a URL uses the OS opener. On this Linux VM a browser may or may not be installed; list rendering is still required proof.
- Issue-less notifications fall back to `https://<host>/`.
