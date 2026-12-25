# The website of Paron

The start page and the documentation of Paron, for paron.dev. Made with
[Astro](https://astro.build) 7, and with Markdown files for the text. It needs Node.js 22.23.4 or newer.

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
* A note starts with `> [!NOTE]` or `> [!WARNING]`, then has its title in bold, an empty
  line (`>`), and its text.
* The heading above a table is also its name for a screen reader, so give each table its own heading.
* A block of commands with the language `sh` gets a copy button.

## Keeping the text correct

The text was checked against commit `58c7237` of this repository. The numbers in
`src/content/docs/coverage.md` come from `docs/COVERAGE.md`: when that file changes, copy them.

## Putting it online

`.github/workflows/website.yml` builds the site and checks its links for each pull request. A
push to `master` that changes the site also puts it online with GitHub Pages.

The address of the site is in the settings of the repository, under **Pages**, and not in a file.
The workflow reads it there, so the site works on a domain of its own and in a folder such as
`github.io/paron/`. After you change the address, run the workflow by hand: **Actions**,
**Website**, **Run workflow**.

Write addresses in the pages from the start of the site, such as `/docs/install/`:
`src/middleware.ts` adds the folder. To test the site in a folder:

```sh
PAGES_BASE_PATH=/paron npm test
```

## Licences

Quicksand, Figtree and JetBrains Mono have the SIL Open Font License 1.1. The texts are in
`public/fonts/`, so the site has them too, and in `src/styles/brand/fonts/`.
