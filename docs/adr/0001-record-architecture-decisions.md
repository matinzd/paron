# 1. Record architecture decisions

Date: 2026-12-20
Status: Accepted

## Context

This project builds iOS apps on Linux. It grows by many small, evidence-driven
steps: a behaviour is read off a real Apple SDK, a piece of clang output or an
observed binary format, then implemented and tested. That has produced a large
number of decisions — some structural (which language, which SDK), some practical
(which linker, which stub format, how a bundle is sealed). Kept only in commits
and code comments, the reasoning behind them is hard to find and easy to undo by
accident.

## Decision

Record architecture decisions as small, numbered documents in `docs/adr/`,
following the format from <https://adr.github.io/>: a title, a date, a status,
and the sections *Context*, *Decision*, *Consequences*.

An ADR is superseded, not edited: a changed mind gets a new ADR whose status
references the old one. `docs/adr/README.md` is the index.

## Consequences

* The why behind a structural choice is one file away, including the options
  that were rejected.
* Decisions that look arbitrary in code (an ivar made public, a forced link
  flag) have a recorded reason, so they survive a future cleanup.
* Writing an ADR costs a few paragraphs; the bar is "would someone undo this
  without understanding why".
