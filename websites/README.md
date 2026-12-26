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
| [`../docs/`](../docs) | The pages of the documentation, in Markdown. This folder has no text of its own |
| `src/pages.js` | Which documents are a page, and their place in the menu |
| `src/values.js` | What a page takes from other files, such as the version of Swift from the installer |
| `src/pages/index.astro` | The start page. Its coverage numbers come from `docs/COVERAGE.md` |
| `src/layouts/Layout.astro` | The header and the footer of each page |
| `src/images/social.html` | The picture of a shared link. `public/social.png` is made from it |
| `src/styles/brand/` | Colours, fonts and components of the design system, copied without changes |
| `src/styles/site.css` | The layout of this site. It has no colours of its own |
| `src/markdown.js` | Turns notes, tables, links and headings into the parts of the design system |
| `src/site.js` | The address of the repository, the name of the command and the line that describes Paron |

To change a colour, change `src/styles/brand/tokens.css`. The two `theme-color` lines in
`src/layouts/Layout.astro` repeat the colour of the page.

## Writing a page

A page is a file in `docs/`, and GitHub shows it well too. Add its name to `src/pages.js`.

* The heading and the first paragraph are the title and the description of the page. The first
  paragraph is one sentence without links.
* Link to another document as a file: `[Install](INSTALL.md#get-the-ios-sdk)`. A file that is not a
  page here becomes a link to GitHub.
* A note starts with `> [!NOTE]` or `> [!WARNING]`, then has its title in bold, an empty
  line (`>`), and its text.
* The heading above a table is also its name for a screen reader, so give each table its own heading.
* A block of commands with the language `sh` gets a copy button.
* Do not write a version, a number or a list that another file has. Link to that document, or write
  `{{name}}` and take the value from its file in `src/values.js`. GitHub shows the name and not the
  value, so do this only where a link does not help.

## The picture of a shared link

After a change of `src/images/social.html`, make the picture again with Chrome:

```sh
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless --hide-scrollbars \
  --user-data-dir="$(mktemp -d)" --window-size=1200,630 --force-device-scale-factor=2 \
  --screenshot=public/social.png "file://$PWD/src/images/social.html"
```

An app such as X can keep the old picture for days. A new file name shows the new one at once.

## Putting it online

`.github/workflows/website.yml` builds the site and checks its links with
[lychee](https://lychee.cli.rs) for each pull request. A push to `master` that changes the site
or a document also puts it online on paron.dev, with GitHub Pages.

The site is built for paron.dev only. The domain is in the settings of the repository, under
**Pages**, and in `astro.config.js`.

## Licences

Quicksand, Figtree and JetBrains Mono have the SIL Open Font License 1.1. The texts are in
`public/fonts/`, so the site has them too, and in `src/styles/brand/fonts/`.
