import { satteri } from "@astrojs/markdown-satteri";
import { defineConfig } from "astro/config";
import { plugins } from "./src/markdown.js";
import { relativeAddresses } from "./src/relative.js";

export default defineConfig({
  site: "https://paron.dev",
  integrations: [relativeAddresses],
  redirects: { "/docs": "/docs/what-is-paron/" },
  // Keeps the spaces between words and links.
  compressHTML: false,
  markdown: {
    syntaxHighlight: false,
    processor: satteri({ hastPlugins: plugins }),
  },
});
