import { satteri } from "@astrojs/markdown-satteri";
import { defineConfig } from "astro/config";
import { plugins } from "./src/markdown.js";

// The workflow takes these from the Pages settings: the folder is empty for a domain
// of its own, and `/paron` on github.io.
const { PAGES_ORIGIN: site, PAGES_BASE_PATH: base = "" } = process.env;

export default defineConfig({
  site,
  base,
  redirects: { "/docs": `${base}/docs/what-is-paron/` },
  // Keeps the spaces between words and links.
  compressHTML: false,
  markdown: {
    syntaxHighlight: false,
    processor: satteri({ hastPlugins: plugins }),
  },
});
