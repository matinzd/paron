# 4. Read both project formats; `.pbxproj` first

Date: 2026-12-21
Status: Accepted (replaces the original decision to support `.pbxproj` only,
which was edited in place and not kept as its own record)

## Context

Xcode writes projects in two formats. The classic one is `.pbxproj`, a NeXTSTEP
property list inside an `.xcodeproj` directory; the newer one is `project.xcproj`
in the same place, JSON with the *same object model* — `objects`, `rootObject`,
`isa`, `buildSettings`, `buildPhases` and the rest of the key names are identical.

Supporting only the older format would have meant refusing projects saved by a
current Xcode; supporting the newer one as a separate model would have meant two
parsers to keep in step.

## Decision

Read both, through one model:

* `.pbxproj` is parsed as a property list;
* `.xcproj` is parsed as JSON and converted into the same property-list values
  (`objectVersion: 77` becomes the text `"77"`, because this model carries
  scalars as text);
* when a project holds both, the `.pbxproj` is read — it is the one the toolchain
  has been tested against longest;
* `xcp project convert` writes a project in the new format, which also gives the
  test suite a way to check that both front ends resolve a real project
  identically.

## Consequences

* Settings resolution, source and resource resolution, the compile database and
  everything downstream are shared; only the syntax differs.
* The JSON reader is a few hundred lines (`xcp::json`) and has no dependencies.
* The format is implemented from the key names Apple's own tooling embeds and from
  round-tripping our fixtures; a project written by Xcode itself is worth adding
  to `fixtures/` as soon as one is available.

## Note, 2026-12-21

The JSON reader is now `xcp::formats::json`.

## Note, 2026-12-24

`xcp` is now called Paron. The command is `paron project convert`, and the JSON reader is
`paron::formats::json`.

## Note, 2026-12-26

What this record says about the shape of `.xcproj` was wrong. The files that Xcode 27.2 writes have
no `objects`, `rootObject` or `isa`: files, targets and settings are nested, and refer to each other by
name. Apple published [the description of the format](https://github.com/apple/xcode-project-format).

The decision stays: one model. `paron` now turns the new shape into the objects of a `.pbxproj`
(`paron::xcproj`), and these parts are different from the decision above:

* a project with both files is an error, because Xcode does not open it either;
* a key or a kind that is not known is an error. Xcode ignores such a key;
* `paron project convert` is gone, because Xcode could not open what it wrote;
* the tests use projects that Xcode wrote, and compare with `xcodebuild -dumpPIF`.

One thing is different from Xcode. Xcode 27.2 takes the name of an app or a dynamic library from the path
of the product in a `.xcproj`, but from the build settings for a `.pbxproj`. When the two names are
not the same, the link step of Xcode fails. `paron` always takes the name from the build settings.
