# What works

What does not is in [`LIMITATIONS.md`](LIMITATIONS.md). How many of the features of Apple's
tools are covered, counted by a script, is in [`COVERAGE.md`](COVERAGE.md).

| Stage | Status |
|---|---|
| Project parsing, settings, sources | done — `.pbxproj` and `.xcproj`, `$(VAR)`/`$(inherited)`, conditions such as `[sdk=iphoneos*]`, `.xcconfig` files, folders that Xcode keeps in step with the disk, `compile_commands.json` |
| Build settings | done for the compilers and the linker: the arguments are those of Xcode 27.2, compared with a recording. A setting of any tool that changes the app and is not applied gives a warning |
| Languages | Swift, C, Objective-C, C++, Objective-C++ and assembly, with the flags of a single file. The Swift files of a target are one module, and Swift and Objective-C can use each other (`-Swift.h` and the bridging header). A file that no tool takes gives the warning that Xcode gives |
| `xcodebuild`-compatible front end | done — `-project`, `-target`, `-scheme` (reads `.xcscheme`), `-configuration`, `-sdk`, `-derivedDataPath`, `-list`, `-showBuildSettings`, `build`, `clean`, `archive`, build settings (`NAME=value`) |
| Target dependencies | static and dynamic libraries, and frameworks with dynamic or static code: they build first with their scripts, and are linked, copied into the app and signed. Code imports a framework of the project as a module or by its headers. An app extension gives a warning ([`LIMITATIONS.md`](LIMITATIONS.md#parts-of-a-project)) |
| Swift packages | done for plain Swift packages — local ones, also as a plain folder of the project, and remote ones (cloned with `git` at the version the project asks for) are built (module plus static library) and linked; a package that depends on other packages or declares resources is refused |
| `.xcconfig` files | done — `baseConfigurationReference` chains, `#include`, `$(inherited)` |
| Frameworks phase | done — `PBXFrameworksBuildPhase` becomes `-framework`/`-l` arguments; an `.xcframework` contributes the slice for the platform being built |
| Copy-files phases | done — each destination is the folder that Xcode uses, also for `$(…)` in its path and for localised files |
| Asset catalogs | image sets, colour sets and the app icon compile into an `Assets.car`, with a warning for what is left out; an `Assets.car` compiled on a Mac is shipped when one sits beside the catalogue |
| String catalogs | done — `.xcstrings` compiles to one `.strings` (or `.stringsdict`) per language |
| Interface files | storyboards compile into a `.storyboardc` and xibs into a `.nib` during packaging (view, table view, navigation and tab bar controllers, view, table views with prototype and static cells, labels, buttons and their plain, gray, tinted and filled styles, text fields, text views, search bars, image views, stack views, scroll views, switches, sliders, steppers, page controls, progress views, activity indicators, outlets, actions, Auto Layout constraints, several scenes, segues, fonts, attributed text, button menus, images, accessibility settings, runtime attributes, translations of the texts in `Base.lproj`). Anything else is refused by name |
| Metal, Core Data, Core ML | **not implemented** — such sources and resources stop the build, naming the compiler they need (`PARON_IGNORE_UNCOMPILED_SOURCES`, `PARON_COPY_UNCOMPILED_RESOURCES` override) |
| Shell script phases | done — run in phase order with the shell of the phase and the environment a script expects; declared inputs and outputs (including `.xcfilelist`) let an up-to-date phase be skipped. A phase for install builds only runs for `archive` |
| Incremental builds | done — objects are reused when the source and the command are unchanged |
| [Swift Build](SWIFT_BUILD.md) | the engine inside Xcode. On Linux it builds, signs and archives iOS apps, and builds test bundles and workspaces. `--engine paron` chooses the old engine, which the other lines of this table describe |
| `paron doctor` | done — says whether this machine can build, whether `swiftc` matches the SDK, where [Swift Build](SWIFT_BUILD.md) is, and what to install |
| Cross-compilation to iOS | done — iOS triples, sysroot, `ld64.lld`, SDK stub preparation, Swift toolchain selection. On Linux, `paron` adds the macros of SwiftUI and SwiftData and what else a Swift toolchain does not have for iOS ([`SWIFT.md`](SWIFT.md)) |
| Linking against the SDK | done — links against Apple's `Foundation.tbd`/`UIKit.tbd` |
| Packaging `.app` | done — bundle layout, `Info.plist` from a file, from build settings or from both, `PkgInfo`, resources |
| Archiving | done — `xcodebuild archive` writes an `.xcarchive` and, with `--ipa`, a `Payload/` zip |
| Signing (ad-hoc) | done — the bundle seals and passes `codesign --verify --strict` |
| Signing (identity) | done — real Apple Development signature, verified by `codesign` |
| Device install | **done** — a bundle built and signed on Linux installs and launches on an iPhone, with `devicectl` or `ideviceinstaller` |
| Simulator | **done** — `-sdk iphonesimulator`, installed and launched with `simctl` |
| Test bundles | **done** — `paron test` builds a `.xctest` and runs it with the platform's agent |
