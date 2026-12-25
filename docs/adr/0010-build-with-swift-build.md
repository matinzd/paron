# 10. Build with Swift Build

Date: 2026-12-24
Status: Accepted

## Context

Paron has a build engine of its own. It chooses the order of the work, the settings and the
arguments of the compilers, and it has to follow every change of Xcode. Workspaces, CocoaPods,
Swift packages with dependencies and build rules are still missing in it.

[Swift Build](https://github.com/swiftlang/swift-build) is the engine inside Xcode. Apple has its
source open, under the Apache 2.0 licence, and it runs on Linux. A [trial](../SWIFT_BUILD.md) built
our example apps with it. Then a prototype built 50 of 74 app targets from 12 open source projects.
The engine of Paron builds 47 of them.

## Decision

Paron builds with Swift Build. Paron keeps what Swift Build does not have on Linux:

* it reads the project and describes it to Swift Build;
* it compiles storyboards, xibs and asset catalogues, in the place of `ibtool` and `actool`;
* it prepares the SDK and the macros;
* it links and signs without Apple's tools;
* it has the commands and the messages of `xcodebuild`.

The engine of Paron stayed the default until Swift Build built every app that it builds. On Linux,
Swift Build is the default since then. The old engine is removed next. [`PLAN.md`](../PLAN.md#swift-build) has the steps.

## Consequences

* New rules of Xcode come with a new version of Swift Build, and not from our own work.
* About 9,000 lines of Rust go away.
* The download grows by 8.5 MB, because it has Swift Build in it, and the program on the disk by 49 MB.
* Paron pins a version of Swift Build and carries small changes to it. Each one is offered to
  Swift Build when it can be useful there.
* When the old engine is removed, [record 5](0005-compile-database-between-resolve-and-build.md) and
  [record 6](0006-toolchain-as-argv-prefixes.md) end with it.

## The options that lost

* **Keep our engine.** We would write the rules of Xcode again, one app at a time, and again after
  each new Xcode.
* **Keep both.** Every feature would need two implementations and two sets of tests.
