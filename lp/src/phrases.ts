import { loadDefaultJapaneseParser } from "budoux";

const parser = loadDefaultJapaneseParser();

const BREAK = "\u200b";
const JAPANESE = /[\u0100-\uffff]/;

const REST = `(?:[^<>"']|"[^"]*"|'[^']*')*>`;
const TAG = new RegExp(`</?[a-zA-Z!]${REST}`, "g");

const SKIPPED = `<(head|script|style|svg|textarea|h1|h2|figure|label)\\b${REST}[\\s\\S]*?</\\1>`;
const RUN = `(?:[^<]|</?(?:a|code)\\b${REST})+`;
const TOKENS = new RegExp(`${SKIPPED}|<!--[\\s\\S]*?-->|(?<run>${RUN})|${TAG.source}`, "g");

function split(text: string) {
  return parser
    .parse(text)
    .reduce(
      (marked, phrase) =>
        marked + (JAPANESE.test(marked.at(-1)!) && JAPANESE.test(phrase[0]) ? BREAK : "") + phrase,
    )
    .replace(/(?<=[」』）])\u200b(?=[ぁ-ん])|(?<=[「『（])\u200b/g, "")
    .replace(/(?<=[^\s\u200b「『（])(?=[「『（])/g, BREAK)
    .replace(/(?<=[、。])(?=[^\s\u200b」』）])/g, BREAK)
    .replace(/・\u200b?/g, `・${BREAK}`)
    .split(/\u200b|([ \n]+)/)
    .filter(Boolean);
}

function wrapRun(run: string) {
  if (!JAPANESE.test(run)) return run;
  const source = run.replaceAll("&nbsp;", "\u00a0").replace(/ (?=[ぁ-ん])/g, "\u00a0");
  const parts = split(source.replace(TAG, ""));
  if (parts.length === 1) return source;

  let rest = source;
  let wrapped = "";
  let pending = "";
  for (const part of parts) {
    const [taken] = rest.match(
      new RegExp(`^(?:(?:${TAG.source})*[^<]){${part.length}}(?:</${REST})*`),
    )!;
    rest = rest.slice(taken.length);
    pending += taken;
    const open = (pending.match(/<\w/g)?.length ?? 0) - (pending.match(/<\//g)?.length ?? 0);
    if (open !== 0) continue;
    if (pending === source) return source;
    wrapped += /^[ \n]+$/.test(pending) ? pending : `<span class="phrase">${pending}</span>`;
    pending = "";
  }
  return wrapped + pending + rest;
}

export function wrapPhrases(html: string) {
  return html.replace(TOKENS, (token, ...args) => (args.at(-1).run ? wrapRun(token) : token));
}
