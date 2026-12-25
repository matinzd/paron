# 5. The compile database is the artefact between resolution and execution

Date: 2026-12-20
Status: Superseded by [record 10](0010-build-with-swift-build.md)

## Context

A build pipeline has three stages: read the project, compute settings and source
lists, then invoke the compiler. Invoking the compiler directly from the
resolver makes the middle stage untestable and hides what was actually run.

## Decision

Resolution produces a compile database — one entry per source file, each with
its working directory, argv and outputs — and the executor consumes only that.
`compile_commands.json` is written as a by-product, which also serves editors
and clang tooling.

## Consequences

* The resolver is tested by inspecting the database (no compiler needed), and
  the executor is tested with fake tools.
* `xcp` prints and replays the exact commands it ran, which is how most ABI and
  flag bugs were found.
* One in-memory format to keep in sync instead of "the code does both".

## Note, 2026-12-21

Until this date the executor built its own commands and `compile_commands.json` was
written only on request. Both now follow this record: the executor runs the
database's entries, and each build writes them to
`<build dir>/<target>/compile_commands.json`. `xcp --compile-db <file>` writes the
database without building, so it leaves out the module paths of Swift packages,
which exist only after a build.

## Note, 2026-12-24

`xcp` is now called Paron, and the command is `paron`.

The engine that this record describes is gone. Swift Build plans the commands and runs them, and it
keeps its plan in its own folder. There is no `compile_commands.json` any more.
