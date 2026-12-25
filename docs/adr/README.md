# Architecture decision records

The decisions that shape Paron, in the format from <https://adr.github.io/>: each
record states the context, the decision, and the consequences — including the
options that lost.

An ADR is never rewritten to say something else. A changed mind gets a new
record that supersedes the old one, and both stay in the index. A fact that stops
being true gets a dated note at the end of the record.

## The build tool

| # | Decision | Status |
|---|---|---|
| [0002](0002-build-with-apples-sdk.md) | Build with Apple's SDK; do not reimplement it | Accepted |
| [0003](0003-rust-for-the-build-tool.md) | Write the build tool in Rust | Accepted |
| [0004](0004-read-both-project-formats.md) | Read both project formats; `.pbxproj` first | Accepted |
| [0005](0005-compile-database-between-resolve-and-build.md) | The compile database is the artefact between resolution and execution | Superseded by 0010 |
| [0006](0006-toolchain-as-argv-prefixes.md) | Model the toolchain as argv prefixes | Superseded by 0010 |
| [0007](0007-package-and-sign-the-app.md) | Packaging and signing are part of the pipeline | Accepted |
| [0008](0008-verification-runs-on-linux-in-a-container.md) | Verify on Linux, in a container, with headless tests | Accepted |
| [0010](0010-build-with-swift-build.md) | Build with Swift Build in the place of our own engine | Accepted |

## Working practices

| # | Decision | Status |
|---|---|---|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0009](0009-every-feature-lands-with-a-test.md) | Every feature lands with a test that asserts observable behaviour | Accepted |

## Adding a record

1. Copy the shape of an existing record: title, `Date:`, `Status:`, then
   *Context*, *Decision*, *Consequences*.
2. Number it with the next free number; never renumber.
3. Add it to the table above.
4. If it replaces an earlier decision, say so in both records' status lines.
