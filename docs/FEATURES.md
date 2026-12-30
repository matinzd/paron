# What works

The parts of an Xcode project that Paron builds today.

What does not work is in the [known limitations](LIMITATIONS.md). How many of the features of Apple's
tools are covered, counted by a script, is in [Coverage](COVERAGE.md).

On Linux, [Swift Build](SWIFT_BUILD.md) plans and runs the build, as in Xcode. On a Mac,
`paron xcodebuild` calls the `xcodebuild` of Xcode, which does all of this.

| Part | On Linux |
|---|---|
| Projects | `.pbxproj` and `.xcproj`, as Xcode 27.2 writes them, `.xcconfig` files, folders that Xcode keeps in step with the disk, projects that refer to others, and workspaces |
| Build settings, build rules and scripts | the ones of Xcode, by Swift Build. A few settings need a library or a linker of Xcode: they give a warning ([more](LIMITATIONS.md#build-settings)) |
| Languages | Swift, C, Objective-C, C++, Objective-C++ and assembly |
| `xcodebuild`-compatible front end | builds, cleans, archives and shows a project, with the common options and build settings ([more](COMMANDS.md#xcodebuild)) |
| Targets | apps, frameworks, static and dynamic libraries, app extensions, also the ones of ExtensionKit, resource bundles, unit tests and aggregate targets. Watch apps are left out with a warning |
| Swift packages | local and remote ones, with dependencies, resources, C code and XCFrameworks (`binaryTarget`). A zipped one needs `unzip` ([more](SWIFT_BUILD.md#binary-targets)) |
| CocoaPods | pods as frameworks and as static libraries, with the scripts that `pod install` writes. They need `rsync`, `file` and `rev` ([more](SWIFT_BUILD.md#the-scripts-of-cocoapods)) |
| Asset catalogues | **Experimental**: image sets (PNG, JPEG, HEIC, PDF and SVG), colour sets, sticker packs and the app icon, also a flat one from an Icon Composer file, compile into an `Assets.car`, with a warning for what is left out; an `Assets.car` compiled on a Mac is shipped when one sits beside the catalogue |
| String catalogues | `.xcstrings` compiles to one `.strings` (or `.stringsdict`) per language |
| Names of resources in code | `Image(.photo)`, `Color(.brand)` and `Text(.welcome)` have the names that Xcode gives them, also `UIImage`, `UIColor` and Objective-C ([more](ASSETS.md#names-in-code)) |
| Storyboards and xibs | **Experimental**: they compile into a `.storyboardc` and a `.nib`, with outlets, actions, constraints, segues and the translations of `Base.lproj`. [Coverage](COVERAGE.md#storyboard-elements) lists each element and setting. Anything else is refused by name |
| Core Data | a model with its versions, and the classes that Xcode writes for it in Swift or Objective-C. Not yet: fetch request templates and mapping models ([more](LIMITATIONS.md#other-files-that-need-a-compiler-of-apple)) |
| Intent definitions | the classes in Swift, and the definition in the app, for the intents from before App Intents. Not yet: the classes in Objective-C ([more](LIMITATIONS.md#other-files-that-need-a-compiler-of-apple)) |
| App Intents | **Experimental**: the description that Siri, Shortcuts and Spotlight read has the intents with nearly every type of value, enums and entities, the queries, Apple's schemas, the settings of widgets, and App Shortcuts with their phrases, also from frameworks and packages. The build names what it leaves out ([more](SWIFT_BUILD.md#app-intents)) |
| Metal, Core ML | **not implemented**: such files stop the build, which names the compiler they need |
| SDK | Apple's own, with stubs that `paron sdk prepare` makes readable for `ld64.lld`. `paron` adds the macros of SwiftUI and SwiftData and what else a Swift toolchain does not have for iOS ([more](SWIFT.md)) |
| Signing | ad-hoc or with an Apple Development identity, each part with its own entitlements; `codesign --verify --strict` accepts the result |
| Archiving | `xcodebuild archive` writes an `.xcarchive` with `.dSYM` files and, with `--ipa`, a `Payload/` zip |
| Device install | an app that was built and signed on Linux installs and launches on an iPhone, with `devicectl` or `ideviceinstaller` |
| Simulator | `-sdk iphonesimulator`; a Mac installs and launches the app with `simctl` |
| Test bundles | `paron test` builds a `.xctest`, and on a Mac runs it with the platform's agent |
| `paron check` | lists everything in a project that stops a build or gives a warning, without a build ([more](BUILD.md#check-a-project-first)) |
| `paron doctor` | says whether this machine can build, whether `swiftc` matches the SDK, where Swift Build is, and what to install |
