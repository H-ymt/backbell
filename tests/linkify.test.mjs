import assert from "node:assert/strict";
import test from "node:test";
import { tokenizeLinks } from "../src/linkify.ts";

await test("stops URL before adjacent Japanese characters and Backlog wiki brackets", () => {
  assert.deepEqual(
    tokenizeLinks("確認: https://example.backlog.jp/view/PROJ-1を確認してください"),
    [
      { kind: "text", value: "確認: " },
      { kind: "link", url: "https://example.backlog.jp/view/PROJ-1" },
      { kind: "text", value: "を確認してください" },
    ],
  );

  assert.deepEqual(tokenizeLinks("[[https://example.com/docs]]"), [
    { kind: "text", value: "[[" },
    { kind: "link", url: "https://example.com/docs" },
    { kind: "text", value: "]]" },
  ]);
});

await test("strips trailing punctuation and unbalanced closing parentheses while keeping balanced ones", () => {
  assert.deepEqual(tokenizeLinks("(https://example.com/path/to/page)."), [
    { kind: "text", value: "(" },
    { kind: "link", url: "https://example.com/path/to/page" },
    { kind: "text", value: ")." },
  ]);

  assert.deepEqual(tokenizeLinks("(see https://en.wikipedia.org/wiki/Backlog_(software)!)"), [
    { kind: "text", value: "(see " },
    { kind: "link", url: "https://en.wikipedia.org/wiki/Backlog_(software)" },
    { kind: "text", value: "!)" },
  ]);
});

await test("ignores non-http(s) schemes and unparseable URL matches", () => {
  assert.deepEqual(tokenizeLinks("javascript:alert(1) file:///etc/passwd mailto:a@example.com"), [
    { kind: "text", value: "javascript:alert(1) file:///etc/passwd mailto:a@example.com" },
  ]);

  assert.deepEqual(tokenizeLinks("broken http://:80/test ok https://example.com?a=1#top"), [
    { kind: "text", value: "broken http://:80/test ok " },
    { kind: "link", url: "https://example.com?a=1#top" },
  ]);
});
