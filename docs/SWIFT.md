# Swift on Linux

What Paron adds to a Swift toolchain for Linux, so that it can build for iOS.

The compiler of the toolchain can make code for iOS, but the files around it are for Linux. `paron`
adds what is missing when it builds. Nothing of this is needed on a Mac, because Xcode has it all. The
code is in [`crates/paron/src/swift`](../crates/paron/src/swift/mod.rs).

## What you need

* A toolchain from swift.org with the major and minor version of the SDK's compiler.
  [Install](INSTALL.md#what-else-you-need) says which one that is. Another version is refused before
  anything compiles.
* `lld-21`. The toolchain has an `ld64.lld` too, but that one refuses to link for iOS. `paron`
  takes another one when it finds it.
* An SDK that `paron sdk pack` copied out of Xcode, on the Mac.

## What `paron` adds

| Missing | Without it | What `paron` does |
| --- | --- | --- |
| Headers for iOS | `no such module 'SwiftShims'`, or headers of Linux that hide those of the SDK | Gives the compiler a folder of resources that has only the headers of clang. It then finds the rest in the SDK |
| The macros of SwiftUI, previews, SwiftData, App Intents and Foundation | `plugin for module 'SwiftUIMacros' not found` | Compiles its own, from [`macros/`](../crates/paron/src/swift/macros). In the iOS 27 SDK `@State` is a macro too, so each SwiftUI app needs them |
| Modules that belong to two frameworks | `unknown attribute 'Query'` | Tells the compiler to load them, as Xcode's does. `@Query` is in the one of SwiftData and SwiftUI. `Map`, `VideoPlayer` and `PhotosPicker` are in others |
| The function behind `#available` | `undefined symbol: ___isPlatformVersionAtLeast`, also from Objective-C | Links [a small one](../crates/paron/src/swift/availability.c) that asks the system |
| The functions that divide complex numbers in C and C++ | `undefined symbol: ___divsc3` or `___divdc3` | Links [its own](../crates/paron/src/swift/complex), from the open source of clang, with the same results as Xcode |
| `libswiftCompatibility56.a`, for iOS 15.0 to 15.3, and those for a static library that was built for an iOS before 15 | An undefined symbol | Links the ones that the Swift project makes from [its open source](../crates/paron/src/swift/compatibility) |
| `libswiftCompatibilityPacks.a`, for types with any number of parameters on an iOS before 17 | The app asks such an iOS for functions that it does not have | Links the one of the Swift project too, before the libraries of the system |
| `libswiftCompatibilitySpan.dylib`, for an app with `Span` on an iOS before 26 | The app does not start on such an iOS | A build puts it in `Frameworks` of the app, as Xcode does. Paron has [the one](../crates/paron/src/swift/compatibility) that the Swift project makes from its open source |
| The modules `Cxx` and `CxxStdlib`, for Swift that uses C++ | `unable to resolve module dependency: 'Cxx'` | Compiles them from [the source of the Swift project](../crates/paron/src/swift/cxx), once for each toolchain. The headers for them come with the toolchain of Linux |

The first build with a toolchain can take a few minutes, and the next ones are much faster. `paron`
compiles its macros and the modules for C++, and the compiler compiles the Swift modules of the SDK. They stay in
`$XDG_CACHE_HOME/paron/swift`, or `~/.cache/paron/swift`. You can delete that folder.

## The source of the Swift project

The modules for C++ and [the macros of Foundation](../crates/paron/src/swift/macros/FoundationMacros) are in the
Swift project under the Apache licence 2.0, and are not changed here. With a new version of Swift, take
them again:

```sh
scripts/update-swift-sources.sh
```

On Linux `cargo test` compiles the modules for C++ for Linux too, and compares their interface with the one
in the toolchain. It fails when the versions are not the same.

## The macros

Apple ships its macros as libraries for macOS. For most of them there is no source, and the ones here
were written to give the same code. `#Predicate`, `#Expression` and `#bundle` are open source. The ones
in the Linux toolchain are for the Foundation of Linux, so Paron compiles them again with the condition
`FOUNDATION_FRAMEWORK`, which the source has for Apple's Foundation.

| Module | Macros |
| --- | --- |
| SwiftUI | `@State`, `@Entry`, `@Animatable`, `@AnimatableIgnored` |
| SwiftData | `@Model`, `@Attribute`, `@Relationship`, `@Transient`, `#Unique`, `#Index`, `@ModelActor`, `@Query` |
| SwiftUI, UIKit and WidgetKit | `#Preview`, `@Previewable` |
| Foundation | `#Predicate`, `#Expression`, `#bundle` |
| AppIntents | `@ComputedProperty`, `@DeferredProperty`, `@UnionValue`, and the ones for Apple's schemas: `@AppIntent(schema:)`, `@AppEntity(schema:)`, `@AppEnum(schema:)`, and the older `@AssistantIntent(schema:)`, `@AssistantEntity(schema:)` and `@AssistantEnum(schema:)` |
| Observation | `@Observable` and the others: the toolchain has them |

A macro that is not in this table stops the build with its name. What else is not possible is in the
[known limitations](LIMITATIONS.md#projects-and-toolchain).

The macros also give the errors and warnings that Apple's give, at the same places. These
things are different on purpose:

* `#Unique<A>([\.b?.x])`, with a `?` or a `!` in the path, stops Apple's plugin with `failed to
  receive result from plugin`. Here it is an error with the path in it.
* `@Query` on a name in backticks makes code that does not compile with Apple's. Here it works.
* `@ComputedProperty` on a name in backticks, and `@UnionValue` on a `package` or `indirect` enum, or
  with a type such as `[Int].Element` or one in backticks, make code that does not compile with
  Apple's. Here they work.
* `@AppIntents.ComputedProperty`, with the name of the module, is an error with Apple's. Here it works.
* With `@UnionValue`, the type `A<Int>.B` has an `A_Int_BResolver`. Apple's calls it `A_IntResolver`,
  as the one of another type in `A<Int>`.
* Apple's copies some comments into the code that it makes.

### How they are tested

Apple's SDK cannot be in the repository. `fixtures/SwiftMacros` has files that use the macros,
what Apple's macros make of them (`.expansions`), and small modules with the declarations that
the macros need. The files with `Errors` in their name are wrong on purpose, and have the
messages of Apple's macros next to them (`.messages`). On Linux `cargo test` compiles the same
files with the macros here, and compares each expansion and each message.

After a change to these files, or with a new Xcode, record Apple's again on a Mac:

```sh
scripts/record-swift-macros.sh
```

A change in the `.expansions` and `.messages` files shows what Apple changed.
