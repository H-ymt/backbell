import { loadDefaultJapaneseParser } from "budoux";

const parser = loadDefaultJapaneseParser();

const BREAK = "\u200b";
const JAPANESE = /[^\u0000-\u00ff]/;

// h1 と h2 は、折り返す位置を HTML で決めている。figure の絵と label は、文字を flex で並べている
const SKIPPED = /<(head|script|style|svg|textarea|h1|h2|figure|label)\b[\s\S]*?<\/\1>/;
const RUN = /(?:[^<]|<\/?(?:a|code)\b[^>]*>)+/;
const TOKENS = new RegExp(`${SKIPPED.source}|<!--[\\s\\S]*?-->|(?<run>${RUN.source})|<[^>]*>`, "g");

/** 折り返さない塊と、その間の空白に分ける */
function split(text: string) {
  return parser
    .parse(text)
    .reduce((marked, phrase) => marked + (JAPANESE.test(marked.at(-1)!) && JAPANESE.test(phrase[0]) ? BREAK : "") + phrase)
    // 閉じ括弧に続く助詞と、開き括弧に続く言葉を、次の行へ送らない
    .replace(/(?<=[」』）])\u200b(?=[ぁ-ん])|(?<=[「『（])\u200b/g, "")
    .replace(/(?<=[^\s\u200b「『（])(?=[「『（])/g, BREAK)
    .replace(/・\u200b?/g, `・${BREAK}`)
    .split(/\u200b|([ \n]+)/)
    .filter(Boolean);
}

function wrapRun(run: string) {
  if (!JAPANESE.test(run)) return run;
  // 英単語に続く助詞を、次の行へ送らない
  const source = run.replaceAll("&nbsp;", "\u00a0").replace(/ (?=[ぁ-ん])/g, "\u00a0");
  const parts = split(source.replace(/<[^>]*>/g, ""));
  if (parts.length === 1) return source;

  let rest = source;
  let wrapped = "";
  let pending = "";
  for (const part of parts) {
    const [taken] = rest.match(new RegExp(`^(?:(?:<[^>]*>)*[^<]){${part.length}}(?:</[^>]*>)*`))!;
    rest = rest.slice(taken.length);
    pending += taken;
    // リンクの途中では塊を閉じない
    const open = (pending.match(/<\w/g)?.length ?? 0) - (pending.match(/<\//g)?.length ?? 0);
    if (open !== 0) continue;
    wrapped += /^[ \n]+$/.test(pending) ? pending : `<span class="phrase">${pending}</span>`;
    pending = "";
  }
  return wrapped + pending + rest;
}

/** 本文を文節ごとの塊に包み、文節の途中で折り返さないようにする */
export function wrapPhrases(html: string) {
  return html.replace(TOKENS, (token, ...args) => (args.at(-1).run ? wrapRun(token) : token));
}
