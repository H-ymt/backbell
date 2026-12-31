import type { APIRoute } from "astro";
import { REPOSITORY } from "../links";

export const prerender = false;

const LATEST_DMG = `${REPOSITORY}/releases/latest/download/Backbell_universal.dmg`;

export const GET: APIRoute = async () => {
  const release = await fetch(LATEST_DMG).catch(() => undefined);
  if (!release?.ok) {
    return new Response("ダウンロードできませんでした。時間をおいて、もう一度お試しください。", {
      status: 502,
      headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store" },
    });
  }
  const headers = new Headers({
    "Content-Type": "application/x-apple-diskimage",
    "Content-Disposition": 'attachment; filename="Backbell.dmg"',
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
  });
  const length = release.headers.get("Content-Length");
  if (length) headers.set("Content-Length", length);
  return new Response(release.body, { headers });
};
