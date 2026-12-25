---
title: Coverage
description: How much of what Apple’s tools accept Paron handles, counted by a script.
order: 110
group: Reference
---

Measured against Xcode 27.2 (27B52).

## Storyboards and asset catalogues

Each feature goes into a small file. Paron and Apple's tool compile it, and the script compares the two results. For asset catalogues, "Same" only means that Paron compiles the set without a warning.

| Area | Apple has | Same | Partly | Refused | Differs | Lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Storyboard elements | 71 | 24 | 0 | 47 | 0 | 0 |
| Settings of those elements | 380 | 233 | 4 | 143 | 0 | 0 |
| Segues | 9 | 8 | 0 | 1 | 0 | 0 |
| Layout attributes of a constraint | 20 | 20 | 0 | 0 | 0 | 0 |
| Control events of an action | 15 | 15 | 0 | 0 | 0 | 0 |
| Runtime attribute types | 10 | 10 | 0 | 0 | 0 | 0 |
| Types and states of a button | 11 | 11 | 0 | 0 | 0 | 0 |
| Other features | 17 | 14 | 0 | 2 | 1 | 0 |
| Kinds of set in an asset catalogue | 22 | 3 | 0 | 19 | 0 | 0 |

<dl class="words">
<div><dt><span class="pn-status pn-status--same"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8.5 3.2 3.2L13 5"/></svg>Same</span></dt><dd>The result is the same as Apple’s.</dd></div>
<div><dt><span class="pn-status pn-status--partly"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.5a5.5 5.5 0 0 0 0 11z" fill="currentColor"/><circle cx="8" cy="8" r="5.5"/></svg>Partly</span></dt><dd>Some values give the same result, and others stop the build.</dd></div>
<div><dt><span class="pn-status pn-status--refused"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8h9"/></svg>Refused</span></dt><dd>The build stops, or prints a warning, and names what is missing.</dd></div>
<div><dt><span class="pn-status pn-status--differs"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 6h10M3 10h10M10 3 6 13"/></svg>Differs</span></dt><dd>It compiles, and the result is not Apple’s.</dd></div>
<div><dt><span class="pn-status pn-status--lost"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 4 8 8M12 4l-8 8"/></svg>Lost</span></dt><dd>It compiles, but the feature is dropped without a message. This is a bug.</dd></div>
</dl>

Another 248 fields of Interface Builder match no setting that the script found. They are not tested, and not in the numbers.

## Projects and build settings

For projects the script counts names. "Known" means that the code of Paron uses the name. It may still ignore a part of it.

| Area | Apple has | Known | Refused | No effect | Not known |
| --- | ---: | ---: | ---: | ---: | ---: |
| Files that a compiler of Xcode reads | 49 | 28 | 20 | 0 | 1 |
| Product types | 23 | 8 | 15 | 0 | 0 |
| Options of xcodebuild | 117 | 12 | 105 | 0 | 0 |
| Build settings that Xcode writes into a new project | 84 | 68 | 1 | 15 | 0 |
| All build settings | 1320 | 360 | 162 | 798 | 0 |

"No effect" means that the setting changes nothing in an app that Paron can build. "Not known" means that no code uses the name, and that there is no message.

The [full report](https://github.com/matinzd/paron/blob/master/docs/COVERAGE.md) lists every feature by name.
