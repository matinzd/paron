// Checks that each link and file of the built site exists, with the section that it names.
import { existsSync, globSync, readFileSync } from "node:fs";

const read = (path) => readFileSync(`dist${path}`, "utf8");
const pages = globSync("**/*.html", { cwd: "dist" }).map((path) => `/${path}`);
const broken = [];
let count = 0;
for (const page of pages) {
  for (const [, link] of read(page).matchAll(/ (?:href|src)="([^"]*)"/g)) {
    if (/^(https?|data):/.test(link)) continue;
    count += 1;
    const url = new URL(link, `http://site${page}`);
    const file = url.pathname.endsWith("/") ? `${url.pathname}index.html` : url.pathname;
    const id = decodeURIComponent(url.hash.slice(1));
    if (!existsSync(`dist${file}`) || (id && !read(file).includes(` id="${id}"`))) broken.push(`${page}: ${link}`);
  }
}
if (broken.length || !count) {
  console.error(`Broken links:\n${broken.join("\n")}`);
  process.exit(1);
}
console.log(`${count} links on ${pages.length} pages work.`);
