# Plan

What is left to do, then what is done and what each step taught.

The pipeline builds, packages, signs and archives Objective-C and Swift apps; see
the stage table in [`FEATURES.md`](FEATURES.md).

## Order

1. **Fix what breaks real apps.** Build open source apps on Linux and fix what stops them. This
   starts with [Swift Build](#swift-build) as the engine, which also does most of step 2.
2. **Workspaces and CocoaPods.** Many older apps and React Native apps need both.
3. **Storyboards.** The old layout guides first, then gesture recognizers, size classes and the
   other elements.
4. **Asset catalogues.** PDF and SVG images, then icons in layers and the other kinds of set.
5. **App Intents.** The macros on Linux, and the description that the system reads.
6. **Ready to release.** App extensions, Core Data models, `.dSYM` files, and the checks below.

Later: a command that takes the arguments of `ibtool`, a check on iOS 16 in GitHub Actions, and
Windows.

### Ready for production

`paron` is ready for production when all of this is true:

* **Real apps build.** Of a fixed list of 30 different open source projects that Xcode builds, at
  least 27 build on Linux without a change to the project, start in the simulator and show the same
  first screen as Xcode's build. The list has at least five apps with CocoaPods, a React Native
  app, an app with a widget and an app with Core Data.
* **A real iPhone runs them.** Three of these apps, built and signed on Linux, run on an iPhone
  with the right icon and images.
* **The App Store takes them.** An upload that was built on Linux is processed, and installs
  through TestFlight.
* **Nothing is lost without a message.** [`COVERAGE.md`](COVERAGE.md) has 0 under **Lost**, and no
  open bug gives a wrong app without a warning.
* **Others can use it.** There is a licence, a release to download and a guide to install it, and
  CI passes.

The estimate of 23 December 2026 is between 9 January and 18 March 2027, for 50 to 85 pull requests.
Reviews and formats that are not known yet decide the date more than the rest.

## Swift Build

`paron` is going to build with [Swift Build](SWIFT_BUILD.md), the engine inside Xcode, and not with
its own engine ([decision](adr/0010-build-with-swift-build.md)). A prototype built 50 of 74 app
targets from 12 open source projects, and the engine of `paron` builds 47. The steps, with a pull
request for each:

1. **Describe more kinds of projects.** A project that refers to another one, copy phases that name
   their folder with a word, file names in other letter case, and apps with a watch app, which is
   left out with a warning.
2. **Launch screens.** An empty one with a warning when `paron` cannot compile the storyboard.
3. **The linker and small tools.** `paron` does what the wrappers of the trial script do.
4. **Swift packages**, with dependencies, resources and C code.
5. **Ship Swift Build**: a fixed version for Intel and ARM processors, with our small changes and
   the one for static frameworks from [SweetPad](https://github.com/sweetpad-dev/sweetpad).
6. **`--engine swift-build`** for `paron xcodebuild build`, with the configuration of the scheme,
   `-destination`, and one place for the compiled modules of the SDK.
7. **Signing, archives and tests** with the app that Swift Build makes.
8. **Text views and search bars in storyboards.** One app built only because `paron` leaves out
   its extension, which has such a storyboard. Swift Build builds the extension.
9. **Make it the default**, when all 47 targets and the tests of the repository pass with it. It
   takes a `-workspace` then, which CocoaPods needs.
10. **Remove the old engine**, about 9,000 lines.

## Next

* **`-exportArchive`.** `--ipa` writes an `.ipa` with the signature of the archive. Xcode can sign an
  archive again for the App Store or for testers, as an options file says.
* **Workspaces.** `-workspace` is refused. `paron` has to read the projects of an `.xcworkspace`,
  find the scheme in one of them, and build a product of one project for another. An app that links a
  library without a dependency on its target needs it too: Xcode finds the target by the name of
  its product.
* **CocoaPods.** It needs workspaces, the resource bundles of a project and aggregate targets. Its
  scripts need the `SCRIPT_INPUT_FILE_…` and `SCRIPT_OUTPUT_FILE_…` variables, and commands that Linux
  does not have, such as `codesign`, `lipo` and `xcrun`. `pod install` still runs first, as with
  Xcode.
* **React Native.** Its apps use CocoaPods, Node and the Hermes compiler. Not tried yet.
* **An app icon that is not there.** When `ASSETCATALOG_COMPILER_APPICON_NAME` names an icon that
  no catalogue has, `actool` stops with an error. `paron` takes the first one, with a warning.
* **PDF and SVG images in a catalogue.** Many apps use them for icons. `actool` draws a
  PDF or an SVG at each scale, and stores the vector too. iOS does not draw the vector
  alone: `imageNamed:` raises an exception without the bitmaps. `paron` cannot draw, so it
  ships the files loose with a warning, and `imageNamed:` does not find them by name.
  It needs a drawing library.
* **A flat icon from an Icon Composer file.** Draw the layers of a `.icon` over its
  background and compile the result as a 1024×1024 app icon. It comes after PDF and SVG,
  because a layer is often an SVG.
* **The rest of asset catalogues.** Image sets, colour sets and the app icon compile
  ([`CAR.md`](CAR.md)). Left out with a warning: symbols, data sets, sprite atlases,
  dark and tinted icons, slicing, and images for a size class or a display gamut. The
  pixel predictor of `dmp2` would make the file smaller.
* **The layered icon of an Icon Composer file.** `actool` also writes the layers,
  gradients, shadow and translucency, from which iOS 26 draws the glass effect, and a
  dark and a tinted picture. How `Assets.car` stores the layers is not decoded.
* **Test a compiled asset catalogue on a real device.** `Assets.car` has only been
  checked in the iOS 27.2 simulator, for images and for the home screen icon.
* **Test an App Store upload with a compiled asset catalogue.** xtool reported
  [uploads stuck in processing](https://github.com/xtool-org/xtool/pull/325) with a
  catalogue written by a similar tool. The store may also ask for a loose 120×120 icon,
  which a single 1024×1024 icon does not give here. Until this is tested, do not rely
  on `paron` for a store build.
* **Build settings that are not applied.** The build warns about sanitizers, coverage, profiles
  and link-time optimization. The first three need a library of the compiler in the app. It also
  warns about the settings of other tools that change an app
  ([`COVERAGE.md`](COVERAGE.md#all-build-settings), **Refused**).
* **App extensions of the project.** They give a warning, and the app does not have them
  ([`LIMITATIONS.md`](LIMITATIONS.md#parts-of-a-project)).
* **Frameworks for other projects.** `.swiftinterface`, `.abi.json` and `.tbd` files, more than one
  architecture, and mergeable libraries.
* **Header maps.** Xcode finds each header of a project by its name alone. `paron` needs its
  folder in a search path.
* **`.dSYM` files, and an archive without symbols.** The container has no `dsymutil`.
* **The files of an app as Xcode writes them.** Binary property lists and `.strings` files,
  compressed PNG files, and embedded frameworks without symbols.
* **Code for the names of resources**, such as `Image(.photo)`, for asset and string catalogues.
  New projects have it on, so their code uses it.
* **The description of App Intents**, `Metadata.appintents`, which the system reads.
* **The rest of Interface Builder.** Simple storyboards and xibs compile, with
  outlets, actions, constraints, segues, navigation, tab bar and table view controllers.
  Other views and other controllers are refused
  ([`LIMITATIONS.md`](LIMITATIONS.md#storyboards-and-xibs)). [`COVERAGE.md`](COVERAGE.md)
  counts what is left.
* **The rest of Apple's macros on Linux.** FoundationModels, AppIntents and TipKit stop the
  build ([`SWIFT.md`](SWIFT.md#the-macros)).
* **Build a Swift app against Apple's SDK in CI.** The licence does not let the repository have
  the SDK, so the tests on Linux use small modules in its place. A build of
  `fixtures/HelloSwiftUI` and `fixtures/HelloiOS` in the container, and a run in the simulator,
  are still done by hand.
* **Find a matching Swift toolchain automatically.** Today its `swiftc` has to be on
  `PATH`.
* **Metal, Core Data and Core ML compilers.** Such files stop the build today, with
  the compiler they need named.
* **Windows.** Parked for later. First test `paron` in WSL and write a guide, then look at Windows
  itself. Nothing of this is tested yet.
* **Device families, watchOS and tvOS** — the platform abstraction is written to
  allow it; nothing else is.

## Done

### 1. A Swift toolchain that matches the SDK

With Swift 6.4.2, Apple's build or the open-source one, a Swift app that imports
UIKit compiles, links against Apple's stubs, packages and seals —
`codesign --verify --deep --strict` reports `valid on disk` for the result.

What it took:

* the compiler's version must match the SDK's; its build tag does not have to. `paron`
  compares major and minor (`6.4`) and refuses a mismatch before compiling;
* `-sdk` is enough for a matching compiler to find the SDK's modules and its own
  `SwiftShims`. `SWIFT_RESOURCE_DIR` is only an override: it adds `-resource-dir`,
  and then the C compiler's builtin headers have to be added back
  (`-Xcc -isystem <toolchain>/usr/lib/clang/<v>/include`) or every Foundation import
  fails on `stdbool.h`;
* `swiftc` drives the link for Swift targets, so it needs `-sdk`, `-use-ld` and
  `-Xlinker -platform_version` rather than clang's `-isysroot`/`-B`/`-Wl,`.

On Linux the toolchain also misses headers, macros and a function of the compiler;
[`SWIFT.md`](SWIFT.md) says what `paron` adds. A UIKit app and a SwiftUI app that were built in the
container run in the iOS 27.2 simulator.

### 2. A real signature

Signing with an Apple Development identity works, verified against `codesign` on
the machine that owns the certificate:

```
Authority=Apple Development: <developer name> (<certificate id>)
Authority=Apple Worldwide Developer Relations Certification Authority
Authority=Apple Root CA
TeamIdentifier=<TEAMID>
Info.plist entries=11
Sealed Resources version=2 rules=10 files=1
```

`paron` assembles the CMS `SignedData` (openssl cannot emit it), embeds the
certificate chain and any provisioning profile, seals the profile's entitlements,
and records the team identifier in the code directory.

What made it work, in the order it was found:

* only the intermediate that **issued** the leaf belongs in the chain — a keychain
  holds G1…G6 of Apple's WWDR authority and the wrong one fails verification
  without explaining why, so `paron` follows the issuer names up from the leaf and
  keeps only those certificates;
* the designated requirement must be the `anchor apple generic` form naming the
  certificate — with `matchExists` 0 and `matchEqual` 1, and the development OID
  stored as content octets rather than DER;
* the two Apple-specific signed attributes (`…100.9.1`, `…100.9.2`) must **not**
  be included: with them a verifier reports the signature as modified.

### 3. Install

A bundle built and signed on Linux installs on a device and launches:

```
$ xcrun devicectl device install app --device <udid> HelloIOSObjC.app
App installed: • bundleID: com.example.hello-ios-objc
$ xcrun devicectl device process launch --device <udid> com.example.hello-ios-objc
Launched application with com.example.hello-ios-objc bundle identifier.
```

What each device error along the way meant, since none of them says what is
wrong:

| Device says | Actually |
|---|---|
| `0xe8008029` code signature version unsupported | entitlements are sealed twice (XML in slot -5, **DER in slot -7**); the DER form starts with `APPLICATION 16` and keeps plist key order |
| `0xe8008016` invalid entitlements | a profile grants capabilities the app never asked for; copying its `keychain-access-groups` wildcard poisons the signature |
| `0xe8008018` identity no longer valid | the bundle was signed with the **oldest** certificate in the PKCS#12, which had expired — `paron` now chooses the newest valid one and its matching key |

### 4. `.xcproj`

`paron` reads the newer JSON format as well as `.pbxproj`, through one model
([ADR 4](adr/0004-read-both-project-formats.md)). A project converted with
`paron project convert` (and with its `project.pbxproj` removed) builds, packages
and signs exactly as before.

The format was derived from the key names Apple's own tooling embeds — they match
`.pbxproj`'s — and verified by round-tripping this repository's fixtures, which
also exercises "both front ends resolve the same project identically". A project
written by Xcode itself would be a valuable addition to `fixtures/`.

### 5. Target dependencies and schemes

* Dependencies build first (`PBXTargetDependency`, with cycles broken rather than
  recursed into), a static-library target is compiled and archived to
  `lib<Name>.a`, and dependents link it. `fixtures/HelloDeps` proves it: a
  library plus an executable that prints what the library returns.
* `-scheme` reads the `.xcscheme` (shared or personal), taking the target from its
  build entries and the configuration from its launch action — so
  `-scheme Everything` builds `HelloDeps` even though no target has that name.

### 6. Real-project settings

The three things a project written by someone else does that this tool used to
ignore:

* **`.xcconfig` files** — `baseConfigurationReference` is followed through the
  group tree, `#include` is expanded in place, and `$(inherited)` extends the
  value from further up. The file is the base layer; the configuration's own
  settings still win.
* **The `Info.plist` from build settings.** `GENERATE_INFOPLIST_FILE` and `INFOPLIST_KEY_…` give
  what Xcode gives, alone or on top of a file, and numbers, dates and data keep their types.
  `fixtures/HelloInfo` has four targets and the results of Xcode, and a test compares them.
* **One Swift module for each target.** One `swiftc` command compiles all the files, by file or
  as a whole module as `SWIFT_COMPILATION_MODE` says. It runs before the other compilers,
  because it writes the header with which Objective-C uses the Swift classes. The dependents of
  a target find its module. `fixtures/HelloModules` has all of these.
* **Frameworks and dynamic libraries of the project.** Each target that another one links or copies
  is built first, also when the project does not list it as a dependency. A framework gets its
  headers and the module map of Xcode before its code compiles, and its Swift module after. The app
  has a signed copy without headers, and an empty library in the place of static code.
  `fixtures/HelloFrameworks` has a framework in Swift and Objective-C, one in each of them alone,
  and a dynamic library. The contents, names and signatures were compared with the build of Xcode.
* **The settings of the compilers and the linker.** `crates/paron/src/flags.tsv` has the default
  value and the arguments of each. `make coverage-record` records what `xcodebuild` passes for
  every value of every setting, and a test compares the two. `fixtures/HelloSettings` prints
  what its settings change, and prints the same when Xcode builds it.
* **`PBXFrameworksBuildPhase`** — frameworks and libraries named by the phase
  become `-framework Name` or a path on the link line, instead of relying on
  `OTHER_LDFLAGS`.
* **`CODE_SIGN_ENTITLEMENTS`** — the app's own entitlements file is what the
  signature carries; the profile's grant only fills in what the app did not ask
  for. With no `--profile`, one that grants the bundle identifier is found
  automatically, preferring the one that lasts longest.

Plus **incremental builds** (an object is reused when its source and its recorded
command are unchanged) and **`paron doctor`**. `fixtures/HelloRealistic` exercises
all of it: an xcconfig chain, a frameworks phase, and an entitlements file.

### 7. Simulator support

`-sdk iphonesimulator` builds for the simulator: the SDK is found through
`$IPHONESIMULATOR_SDK` or Xcode, the triple carries `-simulator`, and the link
uses `-platform_version ios-simulator`. The bundle records the platform keys a
launcher checks (`CFBundleSupportedPlatforms`, `MinimumOSVersion`,
`UIDeviceFamily`).

Two things had to be right before the simulator would run it, and neither error
said so:

* an ad-hoc signature must have **no team** — a `teamOffset` pointing at an empty
  string reads as "this code has a team, and its signature does not validate";
* the bundle's `Info.plist` needs the platform keys, or the app installs and the
  launcher refuses to start it.

`xcrun simctl install booted` + `simctl launch booted` then show the app running.

### 8. Copy-files and shell script phases

* **`PBXCopyFilesBuildPhase`** puts files in the folder that Xcode puts them in, measured for
  each `dstSubfolderSpec`, with `dstPath` inside it. They are sealed into the signature with
  everything else.
* **`PBXShellScriptBuildPhase`** runs in phase order: scripts before the sources
  phase generate code, scripts after it work on the bundle and run once it exists
  — before signing, so their output is sealed. They get `ACTION`,
  `CONFIGURATION`, `TARGET_NAME`, `SRCROOT`, `PROJECT_DIR`, `BUILT_PRODUCTS_DIR`
  and `PLATFORM_NAME`, with absolute paths (a relative one resolves against the
  project and writes the output somewhere else). `PARON_SKIP_SCRIPTS=1` skips them.

The signature of a simulator build carries **no entitlements**: it is signed ad-hoc, and a
restricted entitlement without a profile behind it is exactly what the simulator
refuses to launch.

### 9. Test bundles

`paron test --project … --target …` builds a unit-test target as a `.xctest`
bundle and runs it with the platform's `xctest` agent in the simulator, reporting
the summary and exiting non-zero when anything fails.

What a test bundle needed, beyond an application:

* the product type `com.apple.product-type.bundle.unit-test` produces
  `<Name>.xctest` with `CFBundlePackageType = BNDL`;
* it links with `-bundle -undefined dynamic_lookup` — no entry point, and the
  host's symbols are resolved at load time;
* `FRAMEWORK_SEARCH_PATHS` has to reach the *compiler* as `-F` (XCTest's headers
  live in the platform's developer frameworks, not in the SDK), and
  `$(DEVELOPER_DIR)` has to be a setting, since projects reference it;
* on macOS the compiler's own linker is used rather than `ld64.lld`, which is
  what a Linux host needs.
