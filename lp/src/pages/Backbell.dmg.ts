import type { APIRoute } from "astro";
import { download } from "../downloads";

export const prerender = false;

export const GET: APIRoute = () =>
  download("Backbell.dmg", { "Content-Disposition": 'attachment; filename="Backbell.dmg"' });
