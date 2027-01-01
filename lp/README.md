# Backbell の LP

起動と公開の手順は [CONTRIBUTING.md](../CONTRIBUTING.md#lp) を参照してください。

## 文言と見た目の決まり

- 見出しは日常語で書き、`API キー` や `キーチェーン` などの用語は本文で説明を添える
- 誇張や、根拠のない「安全」「安心」の言い切りを避け、制約も先に伝える
- Backlog のロゴは、公式と誤解されないよう使わない
- 実アプリを描いた絵の文言と並び順は、実アプリに合わせる
- 動く絵は画面に入ったときに一度だけ再生し、動きを減らす設定の人には最後の場面を見せる
- よくある質問は [`src/faq.ts`](src/faq.ts) だけに書く。`top` を付けたものはトップにも載る
- 更新履歴は [`src/changelog.ts`](src/changelog.ts) に、使う人にとって何が変わったかを日常語で書く
- ロードマップは [`src/roadmap.ts`](src/roadmap.ts) に、何ができるようになるかを書き、時期は書かない。絵（`art`）は省略できる。項目を変えたら `UPDATED` も直す

## フォント

[`subset-fonts.mjs`](subset-fonts.mjs) が、`src/` に出てくる文字だけのフォントを起動時とビルド時に `fonts/` へ作ります。開発中に新しい文字を足して字形が変わったときは、開発サーバーを起動し直してください。

## 素材を書き出し直す

コマンドはリポジトリのルートで実行します。

### 動画

[`scene.html`](scene.html) を変えたら書き出し直します。幅の狭い画面に配る小さい版も一緒に書き出します。Google Chrome と ffmpeg が必要です。`scene.html` をブラウザで開くと、そのまま再生できます。

```bash
node lp/render.mjs
```

### OGP 画像

[`ogp.html`](ogp.html) を変えたら、[`public/ogp.png`](public/ogp.png) を書き出し直します。

```bash
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --user-data-dir="$(mktemp -d)" --allow-file-access-from-files --hide-scrollbars --window-size=1200,630 --virtual-time-budget=5000 --screenshot="$PWD/lp/public/ogp.png" "file://$PWD/lp/ogp.html"
```

### 実アプリの静止画

`verify-backbell` スキルで検証用の Backbell を起動し、`control-backbell mock lp` で撮影用のお知らせに切り替えて、`control-backbell capture` で撮ります。
