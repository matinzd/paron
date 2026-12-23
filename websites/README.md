# The website of Paron

The start page and the documentation of Paron, for paron.dev. Made with
[Astro](https://astro.build) 7, and with Markdown files for the text. It needs Node.js 22.23 or newer.

```sh
npm ci
npm run dev     # look at the site on http://localhost:4321
npm test        # build the site, and find broken links
npm run build   # write the site to dist/
```

## Where things are

| Path | What |
| --- | --- |
| `src/content/docs/` | The pages, in Markdown. `order` is the place in the menu, and `group` the part of it |
| `src/pages/index.astro` | The start page. Its coverage numbers come from `src/content/docs/coverage.md` |
| `src/layouts/Layout.astro` | The header and the footer of each page |
| `src/styles/brand/` | Colours, fonts and components of the design system, copied without changes |
| `src/styles/site.css` | The layout of this site. It has no colours of its own |
| `src/markdown.js` | Turns notes, tables, links and headings into the parts of the design system |
| `src/site.ts` | The address of the repository and the name of the command, for the start page, the header and the footer |

To change a colour, change `src/styles/brand/tokens.css`. The two `theme-color` lines in
`src/layouts/Layout.astro` repeat the colour of the page.

## Writing a page

The pages are plain Markdown, and GitHub shows them well too.

* Link to another page as a file: `[Install](install.md#get-the-ios-sdk)`.
* A note starts with `> [!NOTE]` or `> [!WARNING]`, and then has its title in bold.
* The heading above a table is also its name for a screen reader, so give each table its own heading.
* A block of commands with the language `sh` gets a copy button.

## Before the site goes live

The repository still calls the tool `xcp`. The pages already say `paron`. After the rename, check:

* the address of the repository, in `src/site.ts` and in the pages;
* the variables `PARON_IDENTITY`, `PARON_LD64_LLD`, `PARON_SKIP_SCRIPTS`,
  `PARON_IGNORE_UNCOMPILED_SOURCES` and `PARON_COPY_UNCOMPILED_RESOURCES`, which are `XCP_…` today;
* the folder `~/.cache/paron/swift`;
* the numbers in `src/content/docs/coverage.md`, which come from `docs/COVERAGE.md`.

The text was checked against commit `d774575` of this repository.

## Licences

Quicksand, Figtree and JetBrains Mono have the SIL Open Font License 1.1. The texts are in
`public/fonts/`, so the site has them too, and in `src/styles/brand/fonts/`.
