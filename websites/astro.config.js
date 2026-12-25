import { satteri } from "@astrojs/markdown-satteri";
import sitemap from "@astrojs/sitemap";
import { defineConfig } from "astro/config";
import { plugins } from "./src/markdown.js";

export default defineConfig({
  site: "https://paron.dev",
  trailingSlash: "always",
  redirects: { "/docs": "/docs/what-is-paron/" },
  integrations: [sitemap()],
  // Keeps the spaces between words and links.
  compressHTML: false,
  markdown: {
    syntaxHighlight: false,
    processor: satteri({ hastPlugins: plugins }),
  },
});
