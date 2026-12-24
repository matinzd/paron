# Swift for iOS on Linux

The compiler of a Swift toolchain for Linux can make code for iOS. The files around it are for
Linux. `paron` adds what is missing when it builds a target with Swift, and does nothing of this
on a Mac. The code is in [`crates/paron/src/swift`](../crates/paron/src/swift/mod.rs).

## What you need

* A toolchain from swift.org with the major and minor version of the SDK's compiler: 6.4 for an
  Xcode 27 SDK. The `swift:6.4` container has one.
* `lld-21`. The toolchain has an `ld64.lld` too, but that one refuses to link for iOS. `paron`
  takes another one when it finds it.
* An SDK that `paron sdk prepare` copied out of Xcode, on the Mac.

## What `paron` adds

| Missing | Without it | What `paron` does |
| --- | --- | --- |
| Headers for iOS | `no such module 'SwiftShims'`, or headers of Linux that hide those of the SDK | Gives the compiler a folder of resources that has only the headers of clang. It then finds the rest in the SDK |
| The macros of SwiftUI, previews, SwiftData and Foundation | `plugin for module 'SwiftUIMacros' not found` | Compiles its own, from [`macros/`](../crates/paron/src/swift/macros). In the iOS 27 SDK `@State` is a macro too, so each SwiftUI app needs them |
| Modules that belong to two frameworks | `unknown attribute 'Query'` | Tells the compiler to load them, as Xcode's does. `@Query` is in the one of SwiftData and SwiftUI. `Map`, `VideoPlayer` and `PhotosPicker` are in others |
| The function behind `#available` | `undefined symbol: ___isPlatformVersionAtLeast`, also from Objective-C | Links [a small one](../crates/paron/src/swift/availability.c) that asks the system |
| `libswiftCompatibility56.a`, for iOS 15.0 to 15.3 | An undefined symbol | `paron sdk prepare` copies it from Xcode. Without it, the build stops and says so |

The first build with a toolchain compiles the macros, which takes about ten seconds. They stay
in `$XDG_CACHE_HOME/paron/swift`, or `~/.cache/paron/swift`. You can delete that folder.

`SWIFT_RESOURCE_DIR` replaces all of this with a folder of your own, so there are no macros.

## The macros

Apple ships its macros as libraries for macOS, without source. The ones here were written to
give the same code. `#Predicate`, `#Expression` and `#bundle` use the library of the Linux
toolchain, and change the name of the module in what it makes. That library refuses three
functions that Apple's accepts, so they are hidden from it and put back:
`localizedStandardContains`, `localizedCompare` and `caseInsensitiveCompare`.

| Module | Macros |
| --- | --- |
| SwiftUI | `@State`, `@Entry`, `@Animatable`, `@AnimatableIgnored` |
| SwiftData | `@Model`, `@Attribute`, `@Relationship`, `@Transient`, `#Unique`, `#Index`, `@ModelActor`, `@Query` |
| SwiftUI, UIKit and WidgetKit | `#Preview`, `@Previewable` |
| Foundation | `#Predicate`, `#Expression`, `#bundle` |
| Observation | `@Observable` and the others: the toolchain has them |

A macro that is not in this table stops the build with its name
([`LIMITATIONS.md`](LIMITATIONS.md)).

The macros also give the errors and warnings that Apple's give, at the same places. Three things
are different on purpose:

* `#Unique<A>([\.b?.x])`, with a `?` or a `!` in the path, stops Apple's plugin with `failed to
  receive result from plugin`. Here it is an error with the path in it.
* `@Query` on a name in backticks makes code that does not compile with Apple's. Here it works.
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
