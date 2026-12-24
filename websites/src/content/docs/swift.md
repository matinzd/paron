---
title: Swift on Linux
description: What Paron adds to a Swift toolchain for Linux, so that it can build for iOS.
order: 50
group: Guides
---

The Swift compiler for Linux can make code for iOS, but the files around it are for Linux. Paron adds what is missing. On a Mac it does nothing of this, because Xcode has it all.

## What you need

- A toolchain from [swift.org](https://www.swift.org/install/linux/) with the major and minor version of the SDK's compiler: 6.4 for the SDK of Xcode 27. Another version is refused before anything compiles.
- `lld-21`. The toolchain has an `ld64.lld` too, but that one does not link for iOS.
- An SDK that `paron sdk prepare` copied. [Install](install.md) shows how.

The first build with a toolchain can take a few minutes, and the next ones are much faster. Paron compiles its macros and keeps them in `~/.cache/paron/swift` (or in `paron/swift` in the folder that `XDG_CACHE_HOME` names), and the compiler compiles the Swift modules of the SDK. You can delete that folder.

## The macros

Apple ships the macros of its frameworks as libraries for macOS. Paron has its own, written to give the same code. Tests compare them with what Apple's macros make.

| Framework | Macros |
| --- | --- |
| SwiftUI | `@State`, `@Entry`, `@Animatable`, `@AnimatableIgnored` |
| SwiftData | `@Model`, `@Attribute`, `@Relationship`, `@Transient`, `#Unique`, `#Index`, `@ModelActor`, `@Query` |
| SwiftUI, UIKit and WidgetKit | `#Preview`, `@Previewable` |
| Foundation | `#Predicate`, `#Expression`, `#bundle` |
| Observation | `@Observable` and the others |

A macro that is not in this table stops the build with its name. Those of FoundationModels, such as `@Generable`, and those of AppIntents and TipKit are still missing.

## Not possible on Linux

- Swift code that uses C++ directly (`SWIFT_OBJC_INTEROP_MODE = objcxx`). Swift can use C++ through Objective-C.
- An app for an iOS before 15, as in Xcode 27.
