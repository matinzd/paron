# 6. Model the toolchain as argv prefixes

Date: 2026-12-20
Status: Accepted

## Context

Commands need to be built for different compilers (clang, swiftc), with or
without wrappers, and the executor has to stay testable with fakes.

## Decision

A `Toolchain { swiftc, clang }` is a pair of argv prefixes. Every command is
constructed by prepending the prefix; nothing knows the absolute path of a
compiler. Wrapper flags (`-Wl,<flag>`) are translated per driver (`-Xlinker`).

## Consequences

* Tests run the whole pipeline against shell stubs instead of a real compiler.
* Switching or wrapping a toolchain is a configuration change.
* Driver-specific quirks live in one place instead of being scattered.
