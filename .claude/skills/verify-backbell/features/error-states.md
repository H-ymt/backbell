# エラー表示

監視できない理由を画面とメニューバーに出し、アプリは動き続ける。

## Sub-features

- `error-missing-key`: API キーが未設定。
- `error-auth`: 401 または 403。お知らせの画面に「設定を開く」が出る。
- `error-rate-limit`: 429。
- `error-network`: 接続が切れた。
- `error-recover`: 原因がなくなると、次の確認で「自動確認はオン」に戻る。一時停止中は「一時停止中」のまま。

## How to get to it (user POV)

- 画面上部のメッセージと、サイドバー下の監視状態
- メニューバーのメニューにある状態の行

## Driving it with control-backbell

キー未設定は、起動直後に確かめる。

```bash
control-backbell wait-text "APIキーが設定されていません"
control-backbell capture error-states/missing-key
```

残りは [設定と接続テスト](settings-connection.md) の手順で保存を終えてから確かめる。

```bash
control-backbell click "お知らせ"
control-backbell mock 401 && control-backbell click "今すぐ確認"
control-backbell wait-text "認証に失敗しました (HTTP 401)"
control-backbell capture error-states/auth
control-backbell mock 429 && control-backbell click "今すぐ確認"
control-backbell wait-text "レート制限に達しました (HTTP 429)"
control-backbell capture error-states/rate-limit
control-backbell mock drop && control-backbell click "今すぐ確認"
control-backbell wait-text "ネットワークエラー"
control-backbell capture error-states/network
control-backbell mock ok && control-backbell click "今すぐ確認"
control-backbell wait-text "自動確認はオン"
control-backbell capture error-states/recover
```

合格の条件: 各段階で `doctor` が通り、`control-backbell tray` の状態の行が次の表のとおりで、どの証拠にも `verify-dummy-key-not-real` が出ない。

| 原因 | サイドバー | メニューバーの状態の行 |
|---|---|---|
| キー未設定 | 未設定 | APIキー未設定 |
| 401 / 403 | エラー | 認証エラー |
| 429 | エラー | レート制限 |
| 接続が切れた | エラー | ネットワークエラー |
| 復旧 | 自動確認はオン | 自動確認はオン |

一覧に未読が残っていると、状態の行の後ろに「（未読 2 件）」が付く。

## Gotchas

- サイドバーの表示は、キー未設定のほかはどのエラーでも「エラー」になる。原因は画面上部のメッセージで見分ける。
- `mock` で 403 は作れない。未検証と報告する。
