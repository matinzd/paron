// Checks the built site in dist/, so run `npm run build` first.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { pages as docs } from "../src/pages.js";
import { summary, tagline } from "../src/site.js";

const pages = ["", ...docs.map((page) => `docs/${page}/`)];
const sitemap = readFileSync("dist/sitemap-0.xml", "utf8");

for (const page of pages) {
  test(`/${page} has its tags for search engines and shared links`, () => {
    const address = `https://paron.dev/${page}`;
    const html = readFileSync(`dist/${page}index.html`, "utf8");
    assert.ok(html.includes(`<link rel="canonical" href="${address}">`));
    assert.ok(html.includes(`<meta property="og:url" content="${address}">`));
    assert.ok(html.includes('<meta property="og:image" content="https://paron.dev/social.png">'));
    assert.ok(html.includes('<meta name="twitter:card" content="summary_large_image">'));
    assert.ok(sitemap.includes(`<loc>${address}</loc>`));
  });
}

test("the sitemap has only these pages", () => {
  assert.equal(sitemap.split("<loc>").length - 1, pages.length);
});

test("the picture has the size that the tags give", () => {
  const png = readFileSync("dist/social.png");
  const html = readFileSync("dist/index.html", "utf8");
  assert.ok(html.includes(`<meta property="og:image:width" content="${png.readUInt32BE(16)}">`));
  assert.ok(html.includes(`<meta property="og:image:height" content="${png.readUInt32BE(20)}">`));
});

test("the pages have the values of the installer", () => {
  const html = readFileSync("dist/docs/install/index.html", "utf8");
  const packages = readFileSync("public/install.sh", "utf8").split('packages="')[1].split('"')[0];
  assert.ok(html.includes(`<code>${packages}</code>`));
});

test("the start page and the coverage page have the numbers of docs/COVERAGE.md", () => {
  const report = readFileSync("../docs/COVERAGE.md", "utf8");
  const [, , total, supported] = report.split("\n").find((line) => line.startsWith("| Storyboard elements |")).split("|").map((cell) => cell.trim());
  for (const page of ["", "docs/coverage/"]) {
    const cells = readFileSync(`dist/${page}index.html`, "utf8").split("Storyboard elements</t")[1].split("</tr>")[0];
    assert.ok(cells.includes(`>${total}</td>`) && cells.includes(`>${supported}</td>`));
  }
});

// When this fails, change src/images/social.html and make public/social.png again: README.md says how.
test("the picture says the same as the start page", () => {
  const text = readFileSync("src/images/social.html", "utf8").replaceAll("<br>", " ");
  assert.ok(text.includes(`<h1>A ${tagline}</h1>`));
  assert.ok(text.includes(`<p>${summary}</p>`));
});
