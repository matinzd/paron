// What the pages take from other files when the site is built. `{{swift}}` in a page is `swift` here.
import { readFileSync } from "node:fs";

// The start of a line, and what follows on it. A build runs in websites/.
const after = (file, start) => {
  const line = readFileSync(file, "utf8").split("\n").find((line) => line.startsWith(start));
  if (!line) throw new Error(`${file} has no line that starts with "${start}"`);
  return line.slice(start.length);
};
const installer = (name) => after("public/install.sh", `${name}=`).replaceAll('"', "");

export const values = {
  swift: installer("swift"),
  packages: installer("packages"),
  ubuntu: installer("ubuntu"),
  glibc: installer("glibc"),
  // `27.2 (27B52).` without the build number.
  xcode: after("../docs/COVERAGE.md", "Measured against Xcode ").split(" ")[0],
};
