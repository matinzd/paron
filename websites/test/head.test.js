// Checks the built site in dist/, so run `npm run build` first.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

const docs = readdirSync("src/content/docs").map((file) => `docs/${file.slice(0, -".md".length)}/`);
const pages = ["", ...docs];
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
