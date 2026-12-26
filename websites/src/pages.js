// The pages of the documentation, in the order of the menu. Each one is a file in docs/.
export const groups = {
  Start: ["what-is-paron", "install", "build", "simulator", "device"],
  Guides: ["swift", "assets", "archive"],
  Reference: ["commands", "features", "limitations", "coverage", "apple"],
};
export const pages = Object.values(groups).flat();
/** `what-is-paron` is docs/WHAT_IS_PARON.md. */
export const fileOf = (page) => `${page.toUpperCase().replaceAll("-", "_")}.md`;
