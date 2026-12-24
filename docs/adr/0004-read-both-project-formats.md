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
