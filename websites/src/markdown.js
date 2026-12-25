// The parts of the design system that Markdown can't write, and Astro has no setting for.
import { satteriHeadingIdsPlugin } from "@astrojs/markdown-satteri";

const element = (tagName, properties, children = []) => ({ type: "element", tagName, properties, children });

const note = (className, paths) => ({
  className,
  icon: { type: "raw", value: `<svg viewBox="0 0 24 24" aria-hidden="true">${paths}</svg>` },
});
const kinds = {
  "[!NOTE]\n": note(["pn-note"], '<path d="M12 11v6M12 7h.01"/><circle cx="12" cy="12" r="9.5"/>'),
  "[!WARNING]\n": note(["pn-note", "pn-note--warning"], '<path d="M12 9.5v4.5M12 17.5h.01M10.4 3.9 2.5 18a1.9 1.9 0 0 0 1.6 2.8h15.8a1.9 1.9 0 0 0 1.6-2.8L13.6 3.9a1.9 1.9 0 0 0-3.2 0z"/>'),
};

// `> [!NOTE]`, the title in bold on the next line, an empty line and the text, as on GitHub.
const notes = {
  name: "notes",
  element: {
    filter: ["blockquote"],
    visit(node, ctx) {
      const [head, ...text] = node.children.filter((child) => child.type === "element");
      const [marker, title, ...more] = head?.children ?? [];
      const kind = kinds[marker?.value];
      if (!kind || title?.tagName !== "strong" || more.length) {
        throw new Error("A note needs [!NOTE] or [!WARNING], a title in bold on the next line, and an empty line");
      }
      ctx.replaceNode(node, element("div", { className: kind.className }, [kind.icon, title, ...text]));
    },
  },
};

// Pages link to each other as files, such as `install.md#rust`, so that the links work on GitHub too.
const links = {
  name: "links",
  element: {
    filter: ["a"],
    visit(node, ctx) {
      const [file, section] = (node.properties.href ?? "").split("#");
      if (file.includes("/") || !file.endsWith(".md")) return;
      ctx.setProperty(node, "href", `/docs/${file.slice(0, -".md".length)}/${section ? `#${section}` : ""}`);
    },
  },
};

const anchors = {
  name: "anchors",
  element: {
    filter: ["h2", "h3"],
    visit(node, ctx) {
      ctx.appendChild(node, element("a", { className: ["anchor"], href: `#${node.properties.id}`, ariaLabel: "Link to this section" }));
    },
  },
};

// Wide tables and blocks of code scroll, so the keyboard must reach them. A table gets the name
// of its section for screen readers.
const scrolling = () => {
  let section;
  return {
    name: "scrolling",
    element: {
      filter: ["h2", "h3", "table", "pre"],
      visit(node, ctx) {
        if (node.tagName === "pre") {
          ctx.setProperty(node, "tabIndex", 0);
        } else if (node.tagName === "table") {
          const ariaLabel = section ?? ctx.data.astro.frontmatter.title;
          ctx.wrapNode(node, element("div", { className: ["pn-table"], tabIndex: 0, role: "region", ariaLabel }));
        } else {
          section = ctx.textContent(node);
        }
      },
    },
  };
};

export const plugins = [notes, links, satteriHeadingIdsPlugin(), anchors, scrolling];
