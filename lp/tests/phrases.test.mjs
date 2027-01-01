import assert from "node:assert/strict";
import test from "node:test";
import { wrapPhrases } from "../src/phrases.ts";

await test("wraps Japanese body text into phrase spans and converts space before hiragana to NBSP", () => {
  const html = "<p>Backlog の通知が届きます。</p>";
  assert.equal(
    wrapPhrases(html),
    '<p><span class="phrase">Backlog\u00a0の</span><span class="phrase">通知が</span><span class="phrase">届きます。</span></p>',
  );
});

await test("does not treat > or < inside attribute values as HTML tags (#72 / 3cfe975)", () => {
  const html = '<input name="environment" value="Backbell > 0.1.0 &lt; 1.0 で確認しました">';
  assert.equal(wrapPhrases(html), html);
});

await test("does not wrap a run that consists of a single link (#76 / f112b95)", () => {
  const html =
    '<div class="actions"><a class="button" href="/Backbell.dmg">Mac 版をダウンロード</a></div>';
  assert.equal(wrapPhrases(html), html);
});

await test("splits phrases after Japanese commas and periods (#76 / cf58634)", () => {
  const html = "<p>アカウントは不要で、名前も入力しません。すぐに始められます</p>";
  const result = wrapPhrases(html);
  assert.match(result, /不要で、<\/span><span class="phrase">名前も/);
  assert.match(result, /入力しません。<\/span><span class="phrase">すぐに/);
});

await test("keeps inline links intact across phrase boundaries", () => {
  const html = '<p>初回だけ、<a href="#first-open">macOS の警告を許可する操作</a>が必要です</p>';
  const result = wrapPhrases(html);
  assert.match(
    result,
    /<span class="phrase"><a href="#first-open">macOS\u00a0の警告を許可する操作<\/a>が<\/span>/,
  );
  assert.equal(result.match(/<a\b/g)?.length ?? 0, 1);
  assert.equal(result.match(/<\/a>/g)?.length ?? 0, 1);
});

await test("starts a phrase at opening brackets and keeps following hiragana attached to closing brackets", () => {
  const html = "<p>設定画面の「このまま開く」を選ぶ</p>";
  assert.equal(
    wrapPhrases(html),
    '<p><span class="phrase">設定画面の</span><span class="phrase">「このまま</span><span class="phrase">開く」を</span><span class="phrase">選ぶ</span></p>',
  );
});

await test("skips headings, form controls, figures, svgs, scripts, and styles", () => {
  for (const tag of ["h1", "h2", "textarea", "svg", "figure", "label", "script", "style"]) {
    const html = `<${tag}>Backlog の通知が届きます。</${tag}>`;
    assert.equal(wrapPhrases(html), html);
  }
});

await test("leaves ASCII-only text untouched", () => {
  const html = "<p>Backbell for macOS 26</p>";
  assert.equal(wrapPhrases(html), html);
});
