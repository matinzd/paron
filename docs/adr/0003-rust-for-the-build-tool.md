# 3. Write the build tool in Rust

Date: 2026-12-20
Status: Accepted

## Context

`xcp` is a CLI that parses Xcode project files, resolves build settings, and
drives clang, swiftc and `ld64.lld`. It has to run on a Linux host with nothing
installed beyond the toolchain, ship as a single artefact, and be testable
without a project on disk.

## Decision

Rust, with a small, deliberately boring set of dependencies (a plist parser is
ours, not a crate; serde for the JSON manifests). Nothing in the build path
shells out except the compilers and the linker themselves.

## Consequences

* `xcp` runs on macOS and Linux unchanged, and its tests need no toolchain: they
  inspect the commands and artefacts it would produce.
* Parsing is the bulk of the work — property lists in three formats, the object
  graph, `$(VAR)` expansion — and it is covered by unit tests rather than by
  eyeballing generated command lines.
* A single binary means the container image needs only the toolchain, not a
  runtime for the tool itself.

## Note, 2026-12-21

"Nothing shells out except the compilers and the linker" no longer holds. The build
also runs `ar`, `openssl` (identity signing and provisioning profiles), `git`
(remote Swift packages) and a project's own script phases. The decision to use Rust
is unchanged.

## Note, 2026-12-24

`xcp` is now called Paron, and the command is `paron`.
