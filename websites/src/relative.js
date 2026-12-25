// Makes each address in the built site relative to its page: `/docs/build/` becomes `../build/`.
// The same build then works on a domain, and in a folder such as github.io/paron.
import { globSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, relative } from "node:path/posix";
import { fileURLToPath } from "node:url";

const addresses = / (?:href|src)="(\/[^"#]*)|url=(\/[^"]*)|url\((\/[^)]*)\)/g;

// GitHub shows this page for every missing address, so it can't know how deep it is.
const base = `<head>
<script>
{ const base = document.createElement("base");
  base.href = location.hostname.endsWith(".github.io") ? \`/\${location.pathname.split("/")[1]}/\` : "/";
  document.head.append(base); }
</script>`;

export const relativeAddresses = {
  name: "relative-addresses",
  hooks: {
    "astro:build:done": ({ dir }) => {
      const cwd = fileURLToPath(dir);
      for (const file of globSync("**/*.{html,css}", { cwd })) {
        const from = dirname(`/${file}`);
        let text = readFileSync(cwd + file, "utf8").replace(addresses, (all, ...found) => {
          const address = found.slice(0, 3).find(Boolean);
          const path = relative(from, address) || ".";
          return all.replace(address, () => address.endsWith("/") ? `${path}/` : path);
        });
        if (file === "404.html") text = text.replace("<head>", () => base).replaceAll('href="#', 'href="404.html#');
        writeFileSync(cwd + file, text);
      }
    },
  },
};
