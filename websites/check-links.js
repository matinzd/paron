// Checks that each link and file of the built site exists, with the section that it names.
// The site is in a folder here, so an address that works only on a domain of its own is broken.
import { existsSync, globSync, readFileSync } from "node:fs";

const root = "http://site/folder/";
const read = (path) => readFileSync(`dist/${path}`, "utf8");
const files = globSync("**/*.{html,css}", { cwd: "dist" });
const broken = [];
let count = 0;
for (const from of files) {
  for (const [, inPage, inStyle] of read(from).matchAll(/(?: (?:href|src)="|;url=)([^"]*)"|url\(([^)]*)\)/g)) {
    const link = inPage ?? inStyle;
    if (/^(https?|data):/.test(link)) continue;
    count += 1;
    const url = new URL(link, root + from);
    // `/outside` doesn't exist, so an address outside the folder is reported.
    const path = url.href.startsWith(root) ? url.pathname.slice("/folder/".length) : "/outside";
    const file = path === "" || path.endsWith("/") ? `${path}index.html` : path;
    const id = decodeURIComponent(url.hash.slice(1));
    if (!existsSync(`dist/${file}`) || (id && !read(file).includes(` id="${id}"`))) broken.push(`${from}: ${link}`);
  }
}
if (broken.length || !count) {
  console.error(`Broken links:\n${broken.join("\n")}`);
  process.exit(1);
}
console.log(`${count} links in ${files.length} files work.`);
