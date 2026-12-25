import { defineMiddleware } from "astro:middleware";

const base = import.meta.env.BASE_URL.replace(/\/$/, "");

// The pages write addresses from the start of the site, such as `/docs/install/`. When the site is
// in a folder, this puts the folder in front of them. Astro does that only for its own files.
export const onRequest = defineMiddleware(async (_, next) => {
  const response = await next();
  if (!base || !response.headers.get("content-type")?.startsWith("text/html")) return response;
  const html = (await response.text()).replace(/ (href|src)="(\/[^"]*)"/g, (all, name, path) =>
    path.startsWith(`${base}/`) ? all : ` ${name}="${base}${path}"`);
  return new Response(html, response);
});
