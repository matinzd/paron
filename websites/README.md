# The website of Paron

The start page and the documentation of Paron, for paron.dev. Made with
[Astro](https://astro.build) 7, and with Markdown files for the text. It needs Node.js 22.23.4 or newer.

```sh
npm ci
npm run dev     # look at the site on http://localhost:4321
npm run build   # write the site to dist/
npm test        # check the tags for search engines and shared links in dist/
```

## Where things are

| Path | What |
| --- | --- |
| `src/content/docs/` | The pages, in Markdown. `order` is the place in the menu, and `group` the part of it |
| `src/pages/index.astro` | The start page. Its coverage numbers come from `src/content/docs/coverage.md` |
| `src/layouts/Layout.astro` | The header and the footer of each page |
| `src/images/social.html` | The picture of a shared link. `public/social.png` is made from it |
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

## The picture of a shared link

After a change of `src/images/social.html`, make the picture again with Chrome:

```sh
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless --hide-scrollbars \
  --user-data-dir="$(mktemp -d)" --window-size=1200,630 --force-device-scale-factor=2 \
  --screenshot=public/social.png "file://$PWD/src/images/social.html"
```

An app such as X can keep the old picture for days. A new file name shows the new one at once.

## Keeping the text correct

The text was checked against commit `58c7237` of this repository. The numbers in
`src/content/docs/coverage.md` come from `docs/COVERAGE.md`: when that file changes, copy them.

## Putting it online

`.github/workflows/website.yml` builds the site and checks its links with
[lychee](https://lychee.cli.rs) for each pull request. A push to `master` that changes the site
also puts it online on paron.dev, with GitHub Pages.

The site is built for paron.dev only. The domain is in the settings of the repository, under
**Pages**, and in `astro.config.js`.

## Licences

Quicksand, Figtree and JetBrains Mono have the SIL Open Font License 1.1. The texts are in
`public/fonts/`, so the site has them too, and in `src/styles/brand/fonts/`.
