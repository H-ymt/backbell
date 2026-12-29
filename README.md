# Backbell

Backbell は Backlog の自分宛ての新着お知らせを OS の通知で知らせる常駐アプリです。
ブラウザを閉じていても、設定した間隔（既定は1分）で Backlog を確認します。
Backlog 非公式のアプリで、現在配布の対象にしているのは macOS 版だけです。

## できること

- 新着の未読お知らせだけを通知し、一度に3件以上届いたときは1通にまとめます。
- 未読一覧またはメニューバーのメニューからお知らせを選択すると、課題がブラウザで開き、Backlog でも既読になります。
- Backlog の自動確認は、30分、1時間、または再開するまでの間、一時停止することができます。
- 新しいバージョンが公開されると画面上部に表示され、「更新して再起動」で更新することができます。

## Backlog へのアクセス

Backbell が Backlog に書き込むのは、アプリから開いたお知らせの既読化だけです。
それ以外に行うのは、お知らせと自分のユーザー情報の取得だけです。
打ち間違えたホストに API キーを送信しないよう、接続先は `backlog.jp`、`backlog.com`、`backlogtool.com` のスペースに限定しています。

## 導入方法

1. [GitHub Releases](https://github.com/H-ymt/backbell/releases) から macOS 版をダウンロードして起動します。
2. アプリの「接続を設定」を選択し、スペースのホスト（例: `example.backlog.jp`）と、設定画面のリンク「Backlog で API キーを発行」から取得した API キーを入力します。
3. 「接続テスト」を選択し、自分のユーザー名が表示されることを確認します。
4. 「テスト通知を送る」を選択し、通知が表示されることを確認します。

通知が表示されないときは、macOS のシステム設定の「通知」で Backbell を許可してください。
Backbell が初めて Backlog を確認したときは既存の未読を記録するだけで、通知は次の新着から届きます。
GitHub Releases に配布版が無いときは、「[起動手順（開発）](#起動手順開発)」に沿ってソースコードから起動してください。

## 制限

- OS の通知をクリックしても課題は開かないため、アプリの未読一覧から開いてください。
- 登録することができるスペースは1つです。
- 未読一覧に表示されるのは、既読を含む最新100件のお知らせのうち、未読のものだけです。

## 設定の保存場所

API キーは macOS ではキーチェーン、Windows では資格情報マネージャーに保存します。
それ以外の設定は `~/.config/backbell/` の `settings.json` に、通知済みのお知らせと一時停止の状態は同じフォルダの `state.json` に保存します。
環境変数 `XDG_CONFIG_HOME` を設定しているときは、その中の `backbell/` に保存します。
Windows で `XDG_CONFIG_HOME` と `HOME` のどちらも設定していないときは、`%APPDATA%\backbell\` に保存します。
普段の設定と分けて動作を確認するときは、環境変数 `BACKLOG_NOTIFY_DATA_DIR` に別のフォルダを指定すると、API キーも分けて保存されます。

## 起動手順（開発）

Rust 1.97 以降、Node.js 26 以上、pnpm が必要です。
さらに、OS ごとに次のものを導入してください。

- macOS: Xcode Command Line Tools
- Windows: Microsoft C++ Build Tools と WebView2 Runtime
- Linux: [`build.yml`](.github/workflows/build.yml) の「Install Linux Tauri dependencies」に記載した apt パッケージ

```bash
git clone https://github.com/H-ymt/backbell.git
cd backbell
pnpm install
pnpm tauri dev
```

Windows で開発中に表示する通知は、発信元が PowerShell と表示されることがあります。

## ビルド

```bash
pnpm tauri build
```

生成したアプリとインストーラーは `src-tauri/target/release/bundle/` に出力されます。
この手順では署名と公証を行わないため、配布するときは「[リリース](#リリース)」の手順を使用してください。

## テスト

```bash
pnpm lint
pnpm fmt:check
pnpm typecheck
pnpm build

cd src-tauri
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
```

GitHub Actions は PR と `main` への push のたびに同じ検査を実行し、`main` への push では続けて macOS と Windows でビルドします。
PR ではこのビルドを実行しないため、OS に固有のコードを変更したときは、マージの前に GitHub Actions の `Build` をそのブランチで手動実行してください。
テストには `test-api-key-not-real` のようなダミーの値を使用し、API キーの実値をリポジトリに含めないでください。
実際の画面の動作は [`verify-backbell`](.claude/skills/verify-backbell/SKILL.md)（macOS 専用）、同じお知らせを二度通知しないことは [`formal-verify-polling`](.claude/skills/formal-verify-polling/SKILL.md) の手順で確認することができます。

## リリース

1. `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` の `version` を同じ値に変更し、`main` にマージします。
2. GitHub Actions の `Release` を `main` で手動実行し、macOS 版を含む Release の下書きを作成します。
3. 下書きのアプリを実機で確認してから公開します。

公開すると、導入済みのアプリに更新が表示されます。
Release が下書きの間と、リポジトリが非公開の間は、更新は表示されません。

### 必要な Secrets

リリースでは署名と公証を行うため、Apple Developer Program への登録が必要です。
次の Secrets は1つでも不足するとビルドの前に失敗します。

- `APPLE_CERTIFICATE`: Developer ID Application 証明書（.p12）を base64 に変換したもの
- `APPLE_CERTIFICATE_PASSWORD`: .p12 のパスワード
- `APPLE_ID`、`APPLE_PASSWORD`、`APPLE_TEAM_ID`: 公証に使用する Apple ID、アプリ用パスワード、チーム ID
- `TAURI_SIGNING_PRIVATE_KEY`: 更新ファイルの署名に使用する秘密鍵の内容

秘密鍵にパスワードを設定したときは、`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` も登録してください。
この秘密鍵を紛失すると、導入済みのアプリに更新を配布することができなくなるため、安全な場所に保管してください。

## ライセンス

[MIT License](LICENSE) で公開しています。
