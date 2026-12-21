# 21. Every feature lands with a test that asserts observable behaviour

Date: 2026-12-20
Status: Accepted

## Context

Reimplemented behaviour is easy to get subtly wrong — an ABI mismatch, a wrong
offset, a filter predictor that is only wrong on some rows. "It compiled and the
fixture printed something" has caught far fewer bugs than targeted assertions.

## Decision

A feature is done when a test proves it: geometry and drawing assert exact
pixels, collections assert contents and ownership, the runtime asserts what
dispatch *and* reflection see, and the build tool asserts generated commands and
exit codes. Tests are headless and run from `make test`.

## Consequences

* Bugs are found at the level they occur — the category/reflection split (ADR
  10) and the literal-freeing crash (ADR 11) were both caught by tests written
  for unrelated features.
* Test code is a first-class part of the repo, and some internal headers exist
  (ADR 12) mainly so tests can look inside.
