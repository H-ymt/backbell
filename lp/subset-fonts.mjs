// gen-interface-jp から、LP の文章に出てくる文字だけのフォントを fonts/ に作る
import { mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import subsetFont from "subset-font";

const SOURCE = fileURLToPath(new URL("src/", import.meta.url));
const PACKAGE = fileURLToPath(new URL("node_modules/gen-interface-jp/", import.meta.url));
const OUT = fileURLToPath(new URL("fonts/", import.meta.url));
const STYLES = ["400.css", "700.css", "display-700.css"];

// 半角の英数字と記号は、文字参照や組み立てた文字列でも現れるので、いつも入れる。
// U+00A0 は入れない。U+0020 と別のファイルに分かれていて、Safari では全角の幅になる。OS のフォントに任せる
const ALWAYS = String.fromCodePoint(...Array.from({ length: 95 }, (_, index) => 0x20 + index));

// ブラウザが既定で使う機能と、CSS で指定している palt・tnum だけを残す
const FEATURES = [
  "calt",
  "ccmp",
  "chws",
  "clig",
  "halt",
  "kern",
  "liga",
  "locl",
  "mark",
  "mkmk",
  "palt",
  "rclt",
  "rlig",
  "tnum",
];

const hex = (character) => `U+${character.codePointAt(0).toString(16).toUpperCase()}`;

async function charactersInUse() {
  const files = (await readdir(SOURCE, { recursive: true })).filter((file) =>
    /\.(astro|ts|css)$/.test(file),
  );
  const texts = await Promise.all(files.map((file) => readFile(join(SOURCE, file), "utf8")));
  return [...new Set(ALWAYS + texts.join(""))].sort();
}

function covers(unicodeRange) {
  const ranges = unicodeRange.split(",").map((range) => {
    const [first, last = first] = range
      .trim()
      .slice(2)
      .split("-")
      .map((code) => parseInt(code, 16));
    return [first, last];
  });
  return (character) =>
    ranges.some(
      ([first, last]) => first <= character.codePointAt(0) && character.codePointAt(0) <= last,
    );
}

async function subsetFace(face, characters) {
  const [, path] = face.match(/url\("(.+?)"\)/);
  const [, unicodeRange] = face.match(/unicode-range:([^;}]+)/);
  const used = characters.filter(covers(unicodeRange));
  if (used.length === 0) return "";
  const font = await subsetFont(await readFile(join(PACKAGE, path)), used.join(""), {
    targetFormat: "woff2",
    keepFeatures: FEATURES,
  });
  await mkdir(dirname(join(OUT, path)), { recursive: true });
  await writeFile(join(OUT, path), font);
  return face.replace(unicodeRange, used.map(hex).join(","));
}

export async function subsetFonts() {
  const characters = await charactersInUse();
  await rm(OUT, { recursive: true, force: true });
  await mkdir(OUT, { recursive: true });
  for (const style of STYLES) {
    const faces = (await readFile(join(PACKAGE, style), "utf8")).match(/@font-face\s*{[^}]*}/g);
    const subsets = await Promise.all(faces.map((face) => subsetFace(face, characters)));
    await writeFile(join(OUT, style), subsets.join(""));
  }
}
