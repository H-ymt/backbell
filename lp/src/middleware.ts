import { defineMiddleware } from "astro:middleware";
import { wrapPhrases } from "./phrases";

export const onRequest = defineMiddleware(async (_, next) => {
  const response = await next();
  if (!response.headers.get("Content-Type")?.startsWith("text/html")) return response;
  return new Response(wrapPhrases(await response.text()), response);
});
