import type { APIRoute } from "astro";
import { download } from "../../downloads";

export const prerender = false;

export const GET: APIRoute = ({ params }) => download(`updates/${params.file}`);
