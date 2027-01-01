# 開発ガイド

Backbell をソースコードから起動、ビルド、リリースする手順です。
アプリの使い方は [README](README.md) を参照してください。

不具合の報告や提案は、サイトの[お問い合わせ](https://backbell.h-ymt.dev/contact/)で受け付けています。
個人で開発しているため、返信や対応は約束できません。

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

macOS では、アプリの形（`.app`）で起動しないと通知を出すことができません。`pnpm tauri dev` では通知が出ないため、「[ビルド](#ビルド)」で生成したアプリで確認してください。
Windows で開発中に表示する通知は、発信元が PowerShell と表示されることがあります。

## ビルド

```bash
pnpm tauri build
```

生成したアプリとインストーラーは `src-tauri/target/release/bundle/` に出力されます。
macOS 版には、通知を出すために必要な簡易署名（ad-hoc 署名）だけが付きます。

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

GitHub Actions は PR と `main` への push のたびに同じ検査を Linux で実行します。
アプリのビルドは GitHub Actions では実行しないため、macOS に固有のコードを変更したときは、マージの前に手元で `pnpm tauri build` を実行してください。
Windows 版はビルドを確かめていません。
テストには `test-api-key-not-real` のようなダミーの値を使用し、API キーの実値をリポジトリに含めないでください。
実際の画面の動作は [`verify-backbell`](.claude/skills/verify-backbell/SKILL.md)（macOS 専用）、同じお知らせを二度通知しないことは [`formal-verify-polling`](.claude/skills/formal-verify-polling/SKILL.md) の手順で確認することができます。

## LP

[`lp/`](lp/) は Astro で作成したサイトで、Cloudflare Workers で公開しています。`/contact/` だけは Worker が描画し、フォームの内容をメールで送ります。文言の決まりと素材の書き出し方は [`lp/README.md`](lp/README.md) にあります。

```bash
pnpm --filter lp dev
pnpm --filter lp build
```

`lp/` か `pnpm-lock.yaml` の変更を `main` にマージすると、Cloudflare の Workers Builds が自動で公開します。
ビルドの設定とログは、Cloudflare のダッシュボードで Worker `backbell` の「Builds」にあります。

お問い合わせの送信には、Cloudflare で次の設定が必要です。検証済みの宛先に送るだけなら、無料プランで使えます。

1. Email Service の Email Sending に、送信元のドメイン `backbell.h-ymt.dev` を追加します。
2. Email Routing の「Destination Addresses」に受け取るアドレスを追加し、届いた確認メールで承認します。
3. 同じアドレスを Worker のシークレット `CONTACT_TO` に登録します。

手元で送信を試すときは、`lp/.dev.vars` に `CONTACT_TO=contact@example.com` と書きます。メールは実際には送られず、内容を保存したファイルの場所がログに出ます。

## 設定の保存場所

API キーは macOS ではキーチェーン、Windows では資格情報マネージャーに保存します。
それ以外の設定は `~/.config/backbell/` の `settings.json` に、通知済みのお知らせと一時停止の状態は同じフォルダの `state.json` に保存します。
「あとで知らせる」の予約も `state.json` に保存し、通知に出す件名、送信者、コメントの先頭を含みます。再通知するか取り消すと消えます。
環境変数 `XDG_CONFIG_HOME` を設定しているときは、その中の `backbell/` に保存します。
Windows で `XDG_CONFIG_HOME` と `HOME` のどちらも設定していないときは、`%APPDATA%\backbell\` に保存します。
普段の設定と分けて動作を確認するときは、環境変数 `BACKLOG_NOTIFY_DATA_DIR` に別のフォルダを指定すると、API キーとログも分けて保存されます。

不具合の調査に使うログは `backbell.log` に保存します。場所は、macOS では `~/Library/Logs/io.github.h-ymt.backbell/`、Windows では `%LOCALAPPDATA%\io.github.h-ymt.backbell\logs\` です。
1つのファイルは 1MB までで、今のファイルと1つ前のファイルだけを残します。外部には送信しません。

- 書くもの: 日時、アプリのバージョン、OS の種類、出来事の種類（起動と終了、確認の結果の変化、一時停止と再開、既読化や更新の失敗など）、HTTP ステータス、新着と未読の件数、お知らせの ID
- 書かないもの: API キー、スペースのホスト名、URL、課題キー、件名、コメント、利用者名、エラーの文言、ライブラリが出すログ

エラーの文言にはホスト名などが入ることがあるため、ログを足すときは失敗の種類だけを書いてください。

## リリース

リリースは手元の Mac でビルドし、LP と同じドメインから配布します。
cargo-about 0.9.3、Rust のターゲット `x86_64-apple-darwin` と `aarch64-apple-darwin`、`cf` での Cloudflare へのサインインが必要です。
`cf` のプロファイルを使い分けているときは、`pnpm release:publish --profile <名前>` のように、LP を置いているアカウントのプロファイルを指定します。

1. `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` の `version` を同じ値に変更し、`main` にマージします。
2. `main` で `pnpm release:build` を実行します。最後に表示される場所に、確認用の dmg ができます。
3. できたアプリを実機で確認します。
4. `pnpm release:publish` を実行し、R2 のバケット `backbell-downloads` に配布するファイルを置きます。
5. `git tag v<version>` でタグを付け、`git push origin v<version>` で送ります。
6. [`lp/src/changelog.ts`](lp/src/changelog.ts) に変更点と公開日を書き、`main` にマージします。[LP](#lp) は自動で公開されます。

`pnpm release:publish` が置くファイルは次の3つです。LP の Worker がこれらをそのまま返します。

| R2 のキー | 公開される URL | 用途 |
| --- | --- | --- |
| `Backbell.dmg` | `/Backbell.dmg` | LP のダウンロードボタン |
| `updates/latest.json` | `/updates/latest.json` | 導入済みのアプリが確認する最新版の情報 |
| `updates/Backbell_<version>.app.tar.gz` | `/updates/Backbell_<version>.app.tar.gz` | 更新の本体 |

`latest.json` を置いた時点で、導入済みのアプリに更新が表示されます。

Apple Developer Program には登録していないため、配布版も簡易署名だけで、Apple の公証は受けていません。
利用者には、LP の「[初めて開くときの手順](https://backbell.h-ymt.dev/#first-open)」で起動を許可してもらいます。

### ライブラリのライセンス表示

使用しているライブラリのライセンスは、`pnpm release:build` の実行時にアプリの `Contents/Resources/licenses/` に入ります。
Rust のライブラリは [`about.toml`](src-tauri/about.toml) の設定で自動的に一覧にします。許可していないライセンスが見つかると失敗するため、内容を確認してから `accepted` に追加してください。
フロントエンドのライブラリや素材を追加したときは、[`tauri.release.conf.json`](src-tauri/tauri.release.conf.json) の `resources` にライセンスのファイルを追加してください。

### 更新ファイルの署名

更新ファイルの署名には、`~/.tauri/backbell.key` の秘密鍵を使用します。
別の場所に置いたときは、環境変数 `TAURI_SIGNING_PRIVATE_KEY` に鍵のパスか内容を指定してください。
秘密鍵にパスワードを設定したときは、`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` も指定してください。
この秘密鍵を紛失すると、導入済みのアプリに更新を配布することができなくなるため、安全な場所に保管してください。
