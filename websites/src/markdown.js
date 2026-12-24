// Turns plain Markdown into the parts of the design system.
import { existsSync } from "node:fs";
import { satteriHeadingIdsPlugin } from "@astrojs/markdown-satteri";

const icons = {
  note: '<path d="M12 11v6M12 7h.01"/><circle cx="12" cy="12" r="9.5"/>',
  warning: '<path d="M12 9.5v4.5M12 17.5h.01M10.4 3.9 2.5 18a1.9 1.9 0 0 0 1.6 2.8h15.8a1.9 1.9 0 0 0 1.6-2.8L13.6 3.9a1.9 1.9 0 0 0-3.2 0z"/>',
};

// `> [!WARNING]` or `> [!NOTE]`, then the title in bold: GitHub shows this as a note too.
const notes = {
  name: "notes",
  element: {
    filter: ["blockquote"],
    visit(node, ctx) {
      const [first, ...rest] = node.children.filter((child) => child.type === "element");
      const kind = /^\[!(NOTE|WARNING)\]\s/.exec(ctx.textContent(first))?.[1].toLowerCase();
      const title = first.children.find((child) => child.tagName === "strong");
      if (!kind || !title) throw new Error("A note needs [!NOTE] or [!WARNING], and a title in bold");
      // The title replaces its paragraph, so other text in it would disappear.
      if (!ctx.textContent(first).trim().endsWith(`]\n${ctx.textContent(title)}`)) {
        throw new Error("A note needs its title on a line of its own, and an empty line (`>`) after it");
      }
      const icon = { type: "raw", value: `<svg viewBox="0 0 24 24" aria-hidden="true">${icons[kind]}</svg>` };
      const className = kind === "note" ? ["pn-note"] : ["pn-note", `pn-note--${kind}`];
      ctx.replaceNode(node, { type: "element", tagName: "div", properties: { className }, children: [icon, title, ...rest] });
    },
  },
};

const parts = () => {
  let section;
  return {
    name: "parts",
    element: {
      filter: ["h2", "h3", "table", "pre", "a"],
      visit(node, ctx) {
        if (node.tagName === "table") {
          // A wide table scrolls, so the keyboard must reach it, and it needs a name.
          const label = section ?? ctx.data.astro.frontmatter.title;
          ctx.wrapNode(node, {
            type: "element", tagName: "div", children: [],
            properties: { className: ["pn-table"], tabIndex: 0, role: "region", ariaLabel: label },
          });
        } else if (node.tagName === "pre") {
          ctx.setProperty(node, "tabIndex", 0);
        } else if (node.tagName === "a") {
          // Pages link to each other as files, so that the links work on GitHub too.
          const [, page, hash = ""] = /^([\w-]+)\.md(#.*)?$/.exec(node.properties.href) ?? [];
          if (!page) return;
          if (!existsSync(new URL(`./${page}.md`, ctx.fileURL))) throw new Error(`No page ${page}.md`);
          ctx.setProperty(node, "href", `/docs/${page}/${hash}`);
        } else {
          section = ctx.textContent(node);
          ctx.appendChild(node, {
            type: "element", tagName: "a", children: [],
            properties: { className: ["anchor"], href: `#${node.properties.id}`, ariaLabel: "Link to this section" },
          });
        }
      },
    },
  };
};

export const plugins = [notes, satteriHeadingIdsPlugin(), parts];
