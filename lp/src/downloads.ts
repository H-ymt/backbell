import { env } from "cloudflare:workers";

export async function download(key: string, extra: Record<string, string> = {}): Promise<Response> {
  const object = await env.DOWNLOADS.get(key);
  if (!object) {
    return new Response("ファイルが見つかりませんでした。", {
      status: 404,
      headers: { "Content-Type": "text/plain; charset=utf-8", "Cache-Control": "no-store" },
    });
  }
  const headers = new Headers({
    "Content-Length": String(object.size),
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
    ...extra,
  });
  object.writeHttpMetadata(headers);
  return new Response(object.body, { headers });
}
