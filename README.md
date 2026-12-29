# Backbell

Backbell は Backlog 非公式のデスクトップ通知常駐アプリです。ブラウザを閉じていても、Backlog の自分宛て未読お知らせを定期取得し、OS のネイティブ通知を出します。macOS / Windows 両対応を見据えて Tauri v2 で構築しています。

Backlog への書き込みは、開いたお知らせの既読化（`POST /api/v2/notifications/:id/markAsRead`）だけです。ほかに呼ぶ Backlog API は、読み取りの `GET /api/v2/notifications` と `GET /api/v2/users/myself` だけです。

## できること

- ウィンドウを閉じても終了せず、トレイ／メニューバーに常駐する
- メニューバー常駐アプリとして動き、macOS では Dock に出さない
- トレイ／メニューバーのネイティブメニューから「お知らせを開く」「今すぐ確認」「一時停止／再開」「設定...」「終了」を操作する。ショートカット表示は `CmdOrCtrl+O` / `CmdOrCtrl+R` / `CmdOrCtrl+,` / `CmdOrCtrl+Q` で、アクセラレータはメニュー表示中またはフォーカス中に有効
- お知らせ画面の見出し横で「今すぐ確認」「一時停止／再開」を操作する
- 左サイドバーで「お知らせ」と「設定」を切り替え、設定画面でスペースホスト、API キー（マスク表示）、確認間隔を変える。入力を確定した時点で保存する
- 監視状態と最終確認時刻をサイドバーに表示する
- 設定画面の「外観」で、画面の配色をシステム（OS に合わせる）、ライト、ダークから選ぶ
- 新しい版が公開されると画面上部に知らせ、「更新して再起動」で入れ替える。確認は起動後に初めて画面を開いたときと、その後 6 時間ごと、または設定画面の「更新を確認」で行う
- 接続テストで自分のユーザー名を表示する
- 設定画面の「OS ログイン時に自動起動」で、ログイン時の自動起動を切り替える
- 設定画面の「テスト通知を送る」で、OS 通知の見え方を確かめる
- 新着の未読お知らせだけ OS 通知する（初回は既存未読をベースライン記録し、一斉通知しない）
- アプリ内の未読一覧かメニューバーのお知らせをクリックすると、課題 URL（課題がない場合はスペースのトップ）をデフォルトブラウザで開き、Backlog でも既読にして一覧から外す。既読にできなかったときも課題は開き、お知らせは未読のまま残してエラーを表示する。OS 通知を出しただけでは既読にしない
- API キー未設定、401/403、ネットワーク断、429 でもクラッシュせず、画面とトレイ状態に表示する

## 前提ツール

- Rust 1.97 以降（stable）
- Node.js 26 以上（Active LTS）
- pnpm または npm
- macOS: Xcode Command Line Tools
- Windows: Microsoft C++ Build Tools、WebView2 Runtime
- Linux でビルドする場合: `libwebkit2gtk-4.1-dev` `libgtk-3-dev` `libayatana-appindicator3-dev` `librsvg2-dev` など

API キーの実値は、コード・設定サンプル・テスト・ドキュメントに書かないでください。

## 起動手順（開発）

### macOS

```bash
# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Node.js / pnpm（例）
brew install node pnpm

cd backbell
pnpm install
pnpm tauri dev
```

初回起動時に macOS の通知許可ダイアログが出ることがあります。許可しないと OS 通知は表示されません。

### Windows

1. [Rust](https://rustup.rs/) を入れる
2. Node.js と pnpm を入れる
3. Visual Studio Build Tools で「C++ によるデスクトップ開発」を入れる
4. WebView2 Runtime が入っていることを確認する（Windows 11 では標準搭載のことが多い）

```powershell
cd backbell
pnpm install
pnpm tauri dev
```

開発中の Windows 通知は、インストール前だと PowerShell の名前とアイコンで出ることがあります。

### Linux（この PoC のビルド確認用）

製品ターゲットは macOS / Windows ですが、Linux でも依存を入れれば `tauri dev` / `cargo test` ができます。

```bash
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
  librsvg2-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev libssl-dev
pnpm install
pnpm tauri dev
```

## ビルド

```bash
pnpm install
pnpm tauri build
```

成果物は `src-tauri/target/release/backbell` と `src-tauri/target/release/bundle/` 以下に出ます。配布用の署名・公証は未実施です。

## リリース

社外へは GitHub Releases で配布します。

1. `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` の `version` を揃えて上げ、`main` に入れる
2. GitHub Actions の `Release` を `main` で手動実行する
3. できた下書きの Release を実機で確認してから公開する

公開すると、配布済みのアプリが Release の `latest.json` を読んで更新を知らせます。下書きのままでは届きません。リポジトリが非公開の間も届きません。

リリース時には署名と公証をします。Apple Developer Program への登録が必要です。次の Secrets が 1 つでも欠けると、ビルド前に失敗します。

- `APPLE_CERTIFICATE`: Developer ID Application 証明書（.p12）を base64 にしたもの
- `APPLE_CERTIFICATE_PASSWORD`: .p12 のパスワード
- `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID`: 公証に使う Apple ID、App 用パスワード、チーム ID
- `TAURI_SIGNING_PRIVATE_KEY`: 更新ファイルに署名する秘密鍵の中身。対になる公開鍵は `tauri.conf.json` の `pubkey` に置く。なくすと、配布済みのアプリに更新を届けられなくなる

秘密鍵にパスワードを付けた場合は `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` も登録します。

配布するのは macOS 版だけです。Windows 版はまだ配布しません。

## テスト

```bash
pnpm install
pnpm lint
pnpm fmt:check
pnpm typecheck
pnpm build

cd src-tauri
cargo check
cargo test
```

Rust のユニットテストは、通知 JSON のパース、初回ベースラインと重複排除、課題 URL 組み立て、HTTP ステータスの分類、既読にしたお知らせを一覧へ戻さないことを対象にしています。結合テストはモック HTTP サーバーに対してポーリングし、新着だけを検知して URL を組み立てることと、指定したお知らせだけを既読にすることを確認します。テスト用キーは `test-api-key-not-real` のようなダミー値だけを使います。

GitHub Actions の雛形は `.github/workflows/build.yml` です。`workflow_dispatch` で手動実行でき、Ubuntu でテスト、macOS / Windows でバンドル確認をします。

## 設定の保存場所

API キーは OS のキーチェーン（macOS Keychain / Windows Credential Manager、Linux は Secret Service）に保存します。それ以外の設定は、アプリのデータディレクトリの `settings.json` に保存します。

- Linux: `$XDG_CONFIG_HOME/backbell/` または `~/.config/backbell/`
- macOS / Windows もホームまたは `%APPDATA%` 配下の同名ディレクトリ
- 検証用に `BACKLOG_NOTIFY_DATA_DIR` で保存先を差し替えられます。キーチェーンの項目も保存先ごとに分かれます

## 通知クリックについて

デスクトップの `tauri-plugin-notification` では、OS 通知クリックのコールバックがプラットフォームによって制限されます。アクション API はモバイル向けです。

そのため PoC では次の方針です。

- **確実な経路:** アプリ内の未読一覧をクリックして課題をブラウザで開く
- **OS 通知:** 新着時にネイティブ通知を出す
- **OS 通知クリック:** プラグイン／OS 仕様上、クリックで課題 URL を開く動作は保証しない

## macOS / Windows 展開時の注意

### macOS

- 通知を出すには、システム設定で本アプリの通知を許可する必要がある
- メニューバー常駐のため、Dock アイコンを出さない Accessory ポリシーにしている
- メニューバーアイコンとメニュー項目は単色テンプレート画像で、ライト／ダークモードに追従する
- 左クリックで Raycast 風のネイティブメニューを出す。ショートカットはメニュー表示中またはフォーカス中に有効
- タイトルバーは Overlay でタイトルを隠し、上部をドラッグ領域にする
- 社外配布するなら Apple Developer のコード署名と Notarization が必要。未署名だと Gatekeeper に止められる
- サンドボックスや Hardened Runtime を付ける場合、ネットワークと通知の権限設計が別途必要

### Windows

- 実行には WebView2 Runtime が必要
- 未署名バイナリは SmartScreen の警告が出やすい
- システムトレイ常駐はタスクバー設定やフォーカス支援の影響を受けることがある
- トレイアイコンのネイティブメニューから「お知らせを開く」「今すぐ確認」「一時停止／再開」「設定...」「終了」とショートカット表示を使用できる
- 標準のタイトルバーを使い、配色は「外観」の設定に合わせる。スクロールバーは Tauri の `scrollBarStyle: fluentOverlay` を指定する

### 共通

- Backlog API キーは個人設定から発行する。リポジトリやログに残さない
- ポーリングは `GET /api/v2/notifications?count=100` のみ。一覧と未読件数に出るのは、既読も含む最新 100 件にある未読だけ。レート制限（429）時は状態表示して次の周期を待つ
- 接続先は `backlog.jp`、`backlog.com`、`backlogtool.com` のスペースに限る。打ち間違えたホストへ API キーを送らないため
- 課題 URL は `https://<host>/view/<issueKey>`。課題が無いお知らせは `https://<host>/` にフォールバックする

## 検証結果

Linux VM（この PoC 作業環境）での結果です。macOS / Windows 実機でのトレイ表示と OS 通知クリックは未実施です。

- `pnpm typecheck` 成功
- `pnpm build`（`tsc` + `vite build`）成功
- `cargo check` 成功
- `cargo test` 成功（ユニット 15 件、結合 4 件）
- `pnpm tauri build --debug --no-bundle` で Linux 向けバイナリ `src-tauri/target/debug/backbell` を生成できた
- 検証スキル `.claude/skills/verify-backbell/` を rename 後の名前に合わせて更新し、launch / doctor / 設定・接続テスト / 保存 / ベースライン確認 / cleanup を実行した
- 接続テストはローカルの読み取り専用モックに対して行い、`検証ユーザー (verify-user)` を表示した
- 設定保存後の再確認で、初回ベースライン（未読 1 件、一斉通知なし）と一覧の `PROJ-1` を確認した
- 形式検証スキル `.claude/skills/formal-verify-polling/` で重複通知を検査し、同じお知らせを二度通知しないことを確かめた
- スクリーンショットはリポジトリに含めていない

Linux では Tauri のトレイクリックイベントが飛ばないため、トレイメニュー操作の自動操作は未完了です。ウィンドウ本体の設定・接続テストは実アプリで確認済みです。

## 未確定

この文書で根拠を示せない仕様は決めていません。

- 複数スペース対応
- Windows 版の配布時期とコード署名
- 本番でのポーリング間隔の最小値（PoC 実装のガードは 15 秒）
- 最新 100 件（API の `count` の上限）より古い未読の取得方針
- 通知音、バッジ、Dock / タスクバー表示の正式仕様
- プロキシ、SSO、IP 制限下での接続要件
- ログの保存期間と個人情報の扱い
- Linux を正式サポート対象に含めるか
