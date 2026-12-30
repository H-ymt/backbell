// scene.html から LP の素材を書き出す: node lp/render.mjs（Google Chrome と ffmpeg が必要）
// 引数に秒数を渡すと、その時点の静止画だけを指定フォルダへ書き出す: node lp/render.mjs <フォルダ> 1.5 7
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";

const CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const FPS = 60;
const [stillsDir, ...stillTimes] = process.argv.slice(2);

const profile = await mkdtemp(join(tmpdir(), "backbell-lp-"));
const chrome = spawn(
  CHROME,
  [
    "--headless=new",
    "--remote-debugging-port=0",
    `--user-data-dir=${profile}`,
    "--no-first-run",
    "--allow-file-access-from-files",
    "about:blank",
  ],
  { stdio: ["ignore", "ignore", "pipe"] },
);

async function debuggerPort() {
  for await (const line of createInterface({ input: chrome.stderr })) {
    const match = line.match(/ws:\/\/127\.0\.0\.1:(\d+)/);
    if (match) return match[1];
  }
  throw new Error("Chrome を起動できませんでした");
}

try {
  const port = await debuggerPort();
  const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const socket = new WebSocket(pages.find((p) => p.type === "page").webSocketDebuggerUrl);
  await once(socket, "open");

  let nextId = 0;
  const pending = new Map();
  socket.addEventListener("message", ({ data }) => {
    const { id, result, error } = JSON.parse(data);
    const waiter = pending.get(id);
    if (!waiter) return;
    pending.delete(id);
    if (error) waiter.reject(new Error(error.message));
    else waiter.resolve(result);
  });
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = ++nextId;
      pending.set(id, { resolve, reject });
      socket.send(JSON.stringify({ id, method, params }));
    });
  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (exceptionDetails)
      throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };
  const resize = (width, height, scale) =>
    send("Emulation.setDeviceMetricsOverride", {
      width,
      height,
      deviceScaleFactor: scale,
      mobile: false,
    });
  const shoot = async () =>
    Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64");
  const out = (name) => new URL(`src/assets/${name}`, import.meta.url).pathname;

  await resize(1440, 900, 3 / 2);
  await send("Page.navigate", { url: new URL("scene.html?export", import.meta.url).href });
  await evaluate(`new Promise((ok) => {
    const wait = () => document.readyState === "complete" && window.renderAt ? ok() : setTimeout(wait, 50);
    wait();
  }).then(() => Promise.all([document.fonts.ready, ...[...document.images].map((i) => i.decode())])).then(() => true)`);

  if (stillsDir) {
    for (const time of stillTimes) {
      await evaluate(`renderAt(${Number(time)})`);
      await writeFile(join(stillsDir, `still-${time}.png`), await shoot());
    }
  } else {
    await evaluate("renderAt(POSTER_AT)");
    await writeFile(out("solution-poster.png"), await shoot());

    const ffmpeg = spawn(
      "ffmpeg",
      [
        "-y",
        "-loglevel",
        "error",
        "-f",
        "image2pipe",
        "-framerate",
        String(FPS),
        "-c:v",
        "png",
        "-i",
        "-",
        "-vf",
        "scale=out_color_matrix=bt709:out_range=tv",
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
        "-c:v",
        "libx264",
        "-crf",
        "16",
        "-preset",
        "veryslow",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
        out("solution.mp4"),
      ],
      { stdio: ["pipe", "inherit", "inherit"] },
    );
    const encoded = once(ffmpeg, "close");
    const frames = FPS * (await evaluate("DURATION"));
    for (let frame = 0; frame < frames; frame++) {
      await evaluate(`renderAt(${frame / FPS})`);
      if (!ffmpeg.stdin.write(await shoot())) await once(ffmpeg.stdin, "drain");
    }
    ffmpeg.stdin.end();
    const [code] = await encoded;
    if (code !== 0) throw new Error(`ffmpeg が終了コード ${code} で失敗しました`);

    // 幅の狭い画面に配る小さい版
    execFileSync("ffmpeg", [
      "-y",
      "-loglevel",
      "error",
      "-i",
      out("solution.mp4"),
      "-vf",
      "scale=1088:680:flags=lanczos",
      "-colorspace",
      "bt709",
      "-color_primaries",
      "bt709",
      "-color_trc",
      "bt709",
      "-c:v",
      "libx264",
      "-crf",
      "20",
      "-preset",
      "veryslow",
      "-pix_fmt",
      "yuv420p",
      "-movflags",
      "+faststart",
      out("solution-small.mp4"),
    ]);
  }
  socket.close();
} finally {
  const closed = once(chrome, "close");
  chrome.kill();
  await closed;
  await rm(profile, { recursive: true, force: true, maxRetries: 5 });
}
