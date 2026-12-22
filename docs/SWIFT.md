# Swift for iOS on Linux

The compiler of a Swift toolchain for Linux can make code for iOS. The files around it are for
Linux. `xcp` adds what is missing when it builds a target with Swift, and does nothing of this
on a Mac. The code is in [`crates/xcp/src/swift`](../crates/xcp/src/swift/mod.rs).

## What you need

* A toolchain from swift.org with the major and minor version of the SDK's compiler: 6.4 for an
  Xcode 27 SDK. The `swift:6.4` container has one.
* `lld-21`. The toolchain has an `ld64.lld` too, but that one refuses to link for iOS. `xcp`
  takes another one when it finds it.
* An SDK that `xcp sdk prepare` copied out of Xcode, on the Mac.

## What `xcp` adds

| Missing | Without it | What `xcp` does |
| --- | --- | --- |
| Headers for iOS | `no such module 'SwiftShims'`, or headers of Linux that hide those of the SDK | Gives the compiler a folder of resources that has only the headers of clang. It then finds the rest in the SDK |
| The macros of SwiftUI, previews and Foundation | `plugin for module 'SwiftUIMacros' not found` | Compiles its own, from [`macros/`](../crates/xcp/src/swift/macros). In the iOS 27 SDK `@State` is a macro too, so each SwiftUI app needs them |
| The function behind `#available` | `undefined symbol: ___isPlatformVersionAtLeast`, also from Objective-C | Links [a small one](../crates/xcp/src/swift/availability.c) that asks the system |
| `libswiftCompatibility56.a`, for iOS 15.0 to 15.3 | An undefined symbol | `xcp sdk prepare` copies it from Xcode. Without it, the build stops and says so |

The first build with a toolchain compiles the macros, which takes about ten seconds. They stay
in `$XDG_CACHE_HOME/xcp/swift`, or `~/.cache/xcp/swift`. You can delete that folder.

`SWIFT_RESOURCE_DIR` replaces all of this with a folder of your own, so there are no macros.

## The macros

Apple ships its macros as libraries for macOS, without source. The ones here were written to
give the same code. `#Predicate`, `#Expression` and `#bundle` use the library of the Linux
toolchain, and change the name of the module in what it makes.

| Module | Macros |
| --- | --- |
| SwiftUI | `@State`, `@Entry` |
| SwiftUI, UIKit and WidgetKit | `#Preview`, `@Previewable` |
| Foundation | `#Predicate`, `#Expression`, `#bundle` |
| Observation | `@Observable` and the others: the toolchain has them |

A macro that is not in this table stops the build with its name
([`LIMITATIONS.md`](LIMITATIONS.md)).

### How they are tested

Apple's SDK cannot be in the repository. `fixtures/SwiftMacros` has files that use the macros,
what Apple's macros make of them (`.expansions`), and small modules with the declarations that
the macros need. On Linux `cargo test` compiles the same files with the macros here, and
compares each expansion.

After a change to these files, or with a new Xcode, record Apple's again on a Mac:

```sh
scripts/record-swift-macros.sh
```

A change in the `.expansions` files shows what Apple changed.
