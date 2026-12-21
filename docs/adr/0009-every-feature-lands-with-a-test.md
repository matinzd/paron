# 9. Every feature lands with a test that asserts observable behaviour

Date: 2026-12-20
Status: Accepted

## Context

Reimplemented behaviour is easy to get subtly wrong — an ABI mismatch, a wrong
offset, a filter predictor that is only wrong on some rows. "It compiled and the
fixture printed something" has caught far fewer bugs than targeted assertions.

## Decision

A feature is done when a test proves it: the build tool asserts generated
commands, artefacts and exit codes. Tests are headless and run from `make test`.

## Consequences

* Bugs are found at the level they occur, often by tests written for unrelated
  features.
* Test code is a first-class part of the repo.
