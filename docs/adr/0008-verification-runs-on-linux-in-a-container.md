# 8. Verify on Linux, in a container, with headless tests

Date: 2026-12-21
Status: Accepted

## Context

Development happens on macOS with Xcode installed; the target is Linux. Trusting
that "it compiles on macOS" is exactly the failure mode this project exists to
remove.

## Decision

* Every feature is verified inside a Linux container image
  (`xcp-linux:latest`: Swift 6.4, rustup, make, `lld-21`), on arm64.
* Artefacts are inspected rather than eyeballed: the compile database, the
  Mach-O header and load commands, the bundle, the `Info.plist`, the signature.
* Copy the tree into the container (`docker cp`) and run there; a bind mount has
  served stale pages to `make`, which produced contradictory results.

## Consequences

* Passing locally means passing on Linux; the compiler in the container is the
  one that matters for ABI questions.
* Tests stay fast and deterministic, and run in CI without extra setup.
* Two environments to keep in step — the cost of the guarantee.

## Note, 2026-12-24

`xcp` is now called Paron, and the image is `paron-linux:latest`.
