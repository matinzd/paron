# 5. The compile database is the artefact between resolution and execution

Date: 2026-12-20
Status: Accepted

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

The code does not follow this record fully. The executor builds its own commands
with the same function the database uses (`compile_arguments`) and does not read the
database. `compile_commands.json` is written only by `xcp --compile-db <file>`, and
it leaves out the include paths of Swift packages.
