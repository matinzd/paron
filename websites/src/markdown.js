// The parts of the design system that Markdown can't write, and Astro has no setting for.
import { satteriHeadingIdsPlugin } from "@astrojs/markdown-satteri";
import { fileOf, pages } from "./pages.js";
import { repository } from "./site.js";
import { values } from "./values.js";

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

// `{{swift}}` in a page becomes the value with this name.
const fill = {
  name: "fill",
  text(node, ctx) {
    if (!node.value.includes("{{")) return;
    let text = node.value;
    for (const [name, value] of Object.entries(values)) text = text.replaceAll(`{{${name}}}`, value);
    if (text.includes("{{")) throw new Error(`src/values.js has no value for a name in "${text}"`);
    ctx.setField(node, "value", text);
  },
};

// The heading of a document and its first paragraph are the title and the description of the page.
const head = () => {
  const found = {};
  return {
    name: "head",
    element: {
      filter: ["h1", "p"],
      visit(node, ctx) {
        const name = node.tagName === "h1" ? "title" : "description";
        if (found[name]) return;
        found[name] = ctx.textContent(node);
        Object.assign(ctx.data.astro.frontmatter, found);
        ctx.removeNode(node);
      },
    },
  };
};

// The documents link to each other as files, such as `INSTALL.md#get-the-ios-sdk`. A file that is
// no page here is on GitHub.
const links = {
  name: "links",
  element: {
    filter: ["a"],
    visit(node, ctx) {
      const { href } = node.properties;
      if (href.startsWith("#") || href.includes(":")) return;
      const [file, section] = href.split("#");
      const page = pages.find((page) => fileOf(page) === file);
      const address = page ? `/docs/${page}/` : new URL(file, `${repository}/blob/master/docs/`).href;
      ctx.setProperty(node, "href", section ? `${address}#${section}` : address);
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

export const plugins = [fill, head, notes, links, satteriHeadingIdsPlugin(), anchors, scrolling];
