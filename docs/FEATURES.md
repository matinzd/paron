# What works

What does not is in [`LIMITATIONS.md`](LIMITATIONS.md). How many of the features of Apple's
tools are covered, counted by a script, is in [`COVERAGE.md`](COVERAGE.md).

On Linux, [Swift Build](SWIFT_BUILD.md) plans and runs the build, as in Xcode. On a Mac,
`paron xcodebuild` calls the `xcodebuild` of Xcode, which does all of this.

| Part | On Linux |
|---|---|
| Projects | `.pbxproj` and `.xcproj`, as Xcode 27.2 writes them, `.xcconfig` files, folders that Xcode keeps in step with the disk, projects that refer to others, and workspaces |
| Build settings, build rules and scripts | the ones of Xcode, by Swift Build. A few settings need a library or a linker of Xcode: they give a warning ([`LIMITATIONS.md`](LIMITATIONS.md#build-settings)) |
| Languages | Swift, C, Objective-C, C++, Objective-C++ and assembly |
| `xcodebuild`-compatible front end | `-project`, `-workspace`, `-target`, `-scheme`, `-configuration`, `-sdk`, `-destination`, `-derivedDataPath`, `-archivePath`, `-list`, `-showBuildSettings`, `build`, `clean`, `archive`, build settings (`NAME=value`) |
| Targets | apps, frameworks, static and dynamic libraries, app extensions, resource bundles, unit tests and aggregate targets. Watch apps are left out with a warning |
| Swift packages | local and remote ones, with dependencies, resources, C code and XCFrameworks (`binaryTarget`). A zipped one needs `unzip` ([`SWIFT_BUILD.md`](SWIFT_BUILD.md#binary-targets)) |
| CocoaPods | pods as frameworks and as static libraries, with the scripts that `pod install` writes. They need `rsync`, `file` and `rev` ([`SWIFT_BUILD.md`](SWIFT_BUILD.md#the-scripts-of-cocoapods)) |
| Asset catalogs | image sets (PNG, JPEG, HEIC, PDF and SVG), colour sets and the app icon, also a flat one from an Icon Composer file, compile into an `Assets.car`, with a warning for what is left out; an `Assets.car` compiled on a Mac is shipped when one sits beside the catalogue |
| String catalogs | `.xcstrings` compiles to one `.strings` (or `.stringsdict`) per language |
| Names of resources in code | `Image(.photo)`, `Color(.brand)` and `Text(.welcome)` have the names that Xcode gives them, also `UIImage`, `UIColor` and Objective-C ([`ASSETS.md`](ASSETS.md#names-in-code)) |
| Interface files | storyboards compile into a `.storyboardc` and xibs into a `.nib` (view, table view, navigation and tab bar controllers, view, table views with prototype and static cells, labels, buttons and their plain, gray, tinted and filled styles, text fields, text views, search bars, image views, stack views, scroll views, switches, sliders, steppers, page controls, progress views, activity indicators, outlets, actions, Auto Layout constraints, several scenes, segues, fonts, attributed text, button menus, images, accessibility settings, runtime attributes, translations of the texts in `Base.lproj`). Anything else is refused by name |
| Metal, Core Data, Core ML | **not implemented**: such files stop the build, which names the compiler they need |
| SDK | Apple's own, with stubs that `paron sdk prepare` makes readable for `ld64.lld`. `paron` adds the macros of SwiftUI and SwiftData and what else a Swift toolchain does not have for iOS ([`SWIFT.md`](SWIFT.md)) |
| Signing | ad-hoc or with an Apple Development identity, each part with its own entitlements; `codesign --verify --strict` accepts the result |
| Archiving | `xcodebuild archive` writes an `.xcarchive` with `.dSYM` files and, with `--ipa`, a `Payload/` zip |
| Device install | an app that was built and signed on Linux installs and launches on an iPhone, with `devicectl` or `ideviceinstaller` |
| Simulator | `-sdk iphonesimulator`; a Mac installs and launches the app with `simctl` |
| Test bundles | `paron test` builds a `.xctest`, and on a Mac runs it with the platform's agent |
| `paron check` | lists everything in a project that stops a build or gives a warning, without a build ([`USAGE.md`](USAGE.md#check-a-project-first)) |
| `paron doctor` | says whether this machine can build, whether `swiftc` matches the SDK, where Swift Build is, and what to install |
