import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..");
const TAURI = join(ROOT, "src-tauri");
const BUNDLE = join(TAURI, "target/universal-apple-darwin/release/bundle");
const BUCKET = "backbell-downloads";
const SITE = "https://backbell.h-ymt.dev";

const read = (path) => readFileSync(join(ROOT, path), "utf8");
const versions = {
  "package.json": JSON.parse(read("package.json")).version,
  "src-tauri/tauri.conf.json": JSON.parse(read("src-tauri/tauri.conf.json")).version,
  "src-tauri/Cargo.toml": /^version = "(.+)"$/m.exec(read("src-tauri/Cargo.toml"))?.[1],
};
const version = versions["package.json"];
if (Object.values(versions).some((found) => found !== version)) {
  fail(`version が揃っていません: ${JSON.stringify(versions)}`);
}

const dmg = join(BUNDLE, `dmg/Backbell_${version}_universal.dmg`);
const archive = join(BUNDLE, "macos/Backbell.app.tar.gz");
const manifest = join(BUNDLE, "latest.json");
const archiveKey = `updates/Backbell_${version}.app.tar.gz`;

function fail(message) {
  console.error(message);
  process.exit(1);
}

function run(command, args, cwd, env = {}) {
  execFileSync(command, args, { cwd, stdio: "inherit", env: { ...process.env, ...env } });
}

function build() {
  mkdirSync(join(TAURI, "target/licenses"), { recursive: true });
  run(
    "cargo",
    [
      "about",
      "generate",
      "--locked",
      "--fail",
      "about.hbs",
      "-o",
      "target/licenses/rust-crates.txt",
    ],
    TAURI,
  );
  run(
    "pnpm",
    [
      "tauri",
      "build",
      "--config",
      "src-tauri/tauri.release.conf.json",
      "--target",
      "universal-apple-darwin",
    ],
    ROOT,
    {
      TAURI_SIGNING_PRIVATE_KEY:
        process.env.TAURI_SIGNING_PRIVATE_KEY ?? join(homedir(), ".tauri/backbell.key"),
    },
  );
  const entry = {
    signature: readFileSync(`${archive}.sig`, "utf8"),
    url: `${SITE}/${archiveKey}`,
  };
  const platforms = Object.fromEntries(
    ["aarch64", "x86_64", "universal"].flatMap((arch) => [
      [`darwin-${arch}`, entry],
      [`darwin-${arch}-app`, entry],
    ]),
  );
  writeFileSync(
    manifest,
    JSON.stringify({ version, notes: "", pub_date: new Date().toISOString(), platforms }, null, 2),
  );
  console.log(`確認するアプリ: ${dmg}`);
}

function publish(flags) {
  const built = JSON.parse(readFileSync(manifest, "utf8")).version;
  if (built !== version) {
    fail(
      `ビルド済みは ${built}、公開しようとしているのは ${version} です。build をやり直してください`,
    );
  }
  const put = (key, file, type) =>
    run(
      "pnpm",
      [
        "--filter",
        "lp",
        "exec",
        "cf",
        "r2",
        "objects",
        "put",
        key,
        "--bucket-name",
        BUCKET,
        "--file",
        file,
        "--content-type",
        type,
        ...flags,
      ],
      ROOT,
    );
  put(archiveKey, archive, "application/gzip");
  put("updates/latest.json", manifest, "application/json");
  put("Backbell.dmg", dmg, "application/x-apple-diskimage");
}

const [step, ...flags] = process.argv.slice(2);
if (step === "build") build();
else if (step === "publish") publish(flags);
else fail("使い方: node scripts/release.mjs <build|publish> [--local]");
