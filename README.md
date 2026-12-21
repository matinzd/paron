# xcp — build iOS apps on Linux

`xcp` builds Xcode projects on a Linux host and produces iOS apps: it parses the
project, resolves settings, cross-compiles with clang and Swift for
`arm64-apple-ios`, links against **Apple's own SDK stubs** with `ld64.lld`, and
packages the result. The app then runs on a device, using Apple's frameworks —
nothing about the SDK is reimplemented, so anything an app imports is available.

Nothing here wraps Xcode or Apple's binaries. The toolchain (clang, swiftc,
`ld64.lld`) is open source and used as-is; the SDK comes from the user's own
Xcode installation. The reasoning is recorded in
[ADR 2](docs/adr/0002-build-with-apples-sdk.md).

## Where it stands

| Stage | Status |
|---|---|
| Project parsing, settings, sources | done — `.pbxproj` and `.xcproj`, `$(VAR)`/`$(inherited)`, `compile_commands.json` |
| `xcodebuild`-compatible front end | done — `-project`, `-target`, `-scheme` (reads `.xcscheme`), `-configuration`, `-sdk`, `-derivedDataPath`, `-list`, `-showBuildSettings`, `build`, `clean`, `archive` |
| Target dependencies | done — dependencies build first, static libraries are archived and linked |
| Swift packages | done for plain Swift packages — local ones and remote ones (cloned with `git` at the version the project asks for) are built (module plus static library) and linked; a package that depends on other packages or declares resources is refused |
| `.xcconfig` files | done — `baseConfigurationReference` chains, `#include`, `$(inherited)` |
| Frameworks phase | done — `PBXFrameworksBuildPhase` becomes `-framework`/`-l` arguments; an `.xcframework` contributes the slice for the platform being built |
| Copy-files phases | done — frameworks and plug-ins are embedded where the loader looks |
| Asset catalogs | images ship as loose files that `imageNamed:` finds, an `AppIcon.appiconset` becomes a real app icon through `CFBundleIcons`, and a compiled `Assets.car` is shipped when one sits beside the sources. Writing a whole `Assets.car` is not possible yet |
| String catalogs | done — `.xcstrings` compiles to one `.strings` (or `.stringsdict`) per language |
| Interface files | storyboards compile into a `.storyboardc` and xibs into a `.nib` during packaging (view and navigation controllers, view, labels, buttons, text fields, image views, outlets, actions, Auto Layout constraints, several scenes, segues, fonts, images, accessibility settings, runtime attributes). Anything else is refused by name |
| Metal, Core Data, Core ML | **not implemented** — such sources and resources stop the build, naming the compiler they need (`XCP_IGNORE_UNCOMPILED_SOURCES`, `XCP_COPY_UNCOMPILED_RESOURCES` override) |
| Shell script phases | done — run in phase order with the environment a script expects; declared inputs and outputs (including `.xcfilelist`) let an up-to-date phase be skipped |
| Incremental builds | done — objects are reused when the source and the command are unchanged |
| `xcp doctor` | done — says whether this machine can build, whether `swiftc` matches the SDK, and what to install |
| Cross-compilation to iOS | done — iOS triples, sysroot, `ld64.lld`, SDK stub preparation, Swift toolchain selection |
| Linking against the SDK | done — links against Apple's `Foundation.tbd`/`UIKit.tbd` |
| Packaging `.app` | done — bundle layout, `Info.plist` variable expansion, resources |
| Archiving | done — `xcodebuild archive` writes an `.xcarchive` and, with `--ipa`, a `Payload/` zip |
| Signing (ad-hoc) | done — the bundle seals and passes `codesign --verify --strict` |
| Signing (identity) | done — real Apple Development signature, verified by `codesign` |
| Device install | **done** — a bundle built and signed on Linux installs and launches on an iPhone, with `devicectl` or `ideviceinstaller` |
| Simulator | **done** — `-sdk iphonesimulator`, installed and launched with `simctl` |
| Test bundles | **done** — `xcp test` builds a `.xctest` and runs it with the platform's agent |

## Build an iOS app

Point `xcp` at the SDK from your Xcode installation; the stubs are prepared for
the linker that is available, and the build ends with an installable bundle:

```sh
export IPHONEOS_SDK=/Applications/Xcode.app/Contents/Developer/Platforms/\
iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk

make ios-app
#   prepared .../iPhoneOS.sdk (678 stub file(s) rewritten) at .sdk-prepared
#       Built fixtures/HelloIOSObjC/.build/HelloIOSObjC/HelloIOSObjC.app for HelloIOSObjC (Debug)
#   ** BUILD SUCCEEDED **
```

The fixture is an ordinary UIKit app — an app delegate, a window, a view
controller with a label, and a resource file:

```
HelloIOSObjC.app/
  HelloIOSObjC     Mach-O 64-bit arm64 executable, 69 KB
  Info.plist       CFBundleIdentifier = com.example.hello-ios-objc, version 1.0 (1)
  greeting.txt     from the target's Copy Bundle Resources phase
```

By hand, with the `xcodebuild`-compatible front end:

```sh
xcp xcodebuild -project <project>.xcodeproj -target <Target> -sdk iphoneos build
```

`-sdk iphoneos` looks for the SDK in `--sdk-root`, then `$IPHONEOS_SDK`, then an
Xcode installation, and fails with a clear error when there is none. Without
`-sdk`, `xcp` builds for the host, which is how the Linux fixtures run.

## Using it

```sh
# An iOS app, from a project file to a bundle.
export IPHONEOS_SDK=/path/to/iPhoneOS.sdk
xcp sdk prepare --sdk "$IPHONEOS_SDK" --out .sdk-prepared
xcp xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos \
    --sdk-root .sdk-prepared build
#   Built .../MyApp.app for MyApp (Debug)
#   ** BUILD SUCCEEDED **

# Inspect a project.
xcp xcodebuild -project MyApp.xcodeproj -list
xcp xcodebuild -project MyApp.xcodeproj -showBuildSettings

# Read an SDK, or compare two releases.
xcp sdk inventory --sdk "$IPHONEOS_SDK" --frameworks UIKit,Foundation --out sdk.json
xcp sdk diff old.json sdk.json
```

Without `-sdk`, `xcp` builds for the host — useful for tools and for trying the
project model out on a Linux binary.

## Quick start

Requires Rust, and for iOS builds clang, `ld64.lld` (in `lld-21`), and an iOS SDK
from an Xcode installation. Signing with an identity also needs `openssl`, and
remote Swift packages need `git`.

```sh
xcp doctor      # is this machine ready? (toolchain, linker, SDK, signing)
make            # build the tool
make test       # the test suite
make ios-app        # the Objective-C fixture, against $IPHONEOS_SDK
make ios-swift-app  # the Swift fixture (needs a swiftc of the SDK's version)
make docker-test   # the suite inside the Linux container
make docker-shell  # a shell on a fresh copy of the tree in the container
```

The container image is `docker/Dockerfile.linux-build`.

## Known limitations

* **Swift needs a toolchain of the SDK's own version** — 6.4.2 for an Xcode 27 SDK.
  It does *not* have to be Apple's build: an open-source 6.4.2
  (`Apple Swift version 6.4.2 (swift-6.4.2-RELEASE)`, installed with `swiftly`)
  compiles, links and runs an app against the 27.2 SDK, verified in the simulator.
  A different major or minor version is refused before anything compiles. On a Mac,
  Xcode's own compiler is a match:

  ```sh
  PATH=$(dirname "$(xcrun -f swiftc)"):$PATH make ios-swift-app
  ```

  `SWIFT_RESOURCE_DIR` is only an override; a compiler finds the SDK's modules and
  its own `SwiftShims` through `-sdk`.
* **Signing works** with an identity, and ad-hoc without one. Ad-hoc:

  ```
  $ codesign --verify --deep --strict HelloIOSObjC.app
  HelloIOSObjC.app: valid on disk
  HelloIOSObjC.app: satisfies its Designated Requirement
  ```

  With `--identity <p12>[:password]`, `--certificate-chain <pem>` and
  `--profile <mobileprovision>` the bundle is signed with a real Apple
  Development certificate — `xcp` assembles the CMS `SignedData` itself, because
  `openssl cms` cannot emit what Apple's verifier reads:

  ```
  $ codesign -dv HelloIOSObjC.app
  Authority=Apple Development: <developer name> (<certificate id>)
  Authority=Apple Worldwide Developer Relations Certification Authority
  Authority=Apple Root CA
  TeamIdentifier=<TEAMID>
  Info.plist entries=11
  Sealed Resources version=2 rules=10 files=1
  ```

  `XCP_IDENTITY` holds the same `<p12>[:password]` value and is the default for
  `--identity` when building with `-sdk iphoneos`. Simulator and host builds ignore
  it. `xcp doctor` checks that the file exists.

  Two details cost real time and are worth knowing: only certificates that
  actually **issued** the leaf can be in the chain (a keychain holds several
  generations of the intermediate, and the wrong one fails verification with no
  explanation, so `xcp` drops them), and
  the two Apple-specific signed attributes (`1.2.840.113635.100.9.1`, `…9.2`)
  must **not** be added — with them a verifier reports the signature as modified.
* **`actool` and `ibtool` are only partly replaced.** Simple storyboards compile and
  catalogue images ship as loose files; see
  [Assets and storyboards](#assets-and-storyboards) for that and for the two
  workflows that cover the rest. What cannot be compiled is refused rather than
  shipped, and compiled artefacts are picked up when they exist.
* **Installing works.** A bundle built and signed on Linux installs and launches
  on a device:

  ```
  $ xcrun devicectl device install app --device <udid> HelloIOSObjC.app
  App installed:
  • bundleID: com.example.hello-ios-objc
  $ xcrun devicectl device process launch --device <udid> com.example.hello-ios-objc
  Launched application with com.example.hello-ios-objc bundle identifier.
  ```

  Signing takes `--identity`, `--certificate-chain` and `--profile`; `xcp`
  picks the newest still-valid certificate out of the PKCS#12 (a keychain
  accumulates years of them, and the first is usually the oldest), selects the
  entitlements the app actually asks for, resolves a wildcard profile's
  `application-identifier`, and seals the entitlements in both the XML and DER
  forms. The install itself is `devicectl` on macOS or `ideviceinstaller` on a
  Linux host with the device attached.
* **The SDK must be supplied.** `xcp` never ships or redistributes it.
* **Both project formats** are read: `.pbxproj` and the newer `.xcproj` JSON
  (`project.xcproj` inside the `.xcodeproj`), which shares the same object model.
  `xcp project convert` writes a project in the new format. `-scheme` reads the
  scheme document (shared or personal), so a scheme's name need not match a
  target's; target dependencies are built in order and static libraries are
  linked.

## Running tests

```sh
xcp test --project MyApp.xcodeproj --target MyAppTests
#   Test Case '-[GreetingTests testAddition]' passed (0.001 seconds).
#   3 test(s) executed, 1 failed.
```

A unit-test target is built as a `.xctest` bundle (linked with `-bundle
-undefined dynamic_lookup`, since a test bundle has no entry point and resolves
its host's symbols when loaded) and handed to the platform's own `xctest` agent in
the simulator. The exit code is 1 when a test fails or when nothing ran. A
build that fails first exits with `xcodebuild`'s code (65).

## Running in the simulator

The simulator is a separate platform to the linker, and the bundle has to say so:

```sh
xcp xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphonesimulator build
xcrun simctl install booted MyApp.app
xcrun simctl launch booted com.example.myapp
```

`-sdk iphonesimulator` finds the simulator SDK (`$IPHONESIMULATOR_SDK` or Xcode),
targets `arm64-apple-ios<version>-simulator`, and links with
`-platform_version ios-simulator`. The bundle records `CFBundleSupportedPlatforms`,
`MinimumOSVersion` and `UIDeviceFamily`, which a launcher checks before it will
run anything — without them the app installs and then refuses to start.

## Assets and storyboards

`actool` compiles `.xcassets` into `Assets.car`, and `ibtool` compiles a
`.storyboard` into a `.storyboardc` and a `.xib` into a `.nib`. `xcp` compiles
simple storyboards itself ([`docs/STORYBOARDS.md`](docs/STORYBOARDS.md) records the
format and what is refused). For the rest, there are three ways to build an app that
needs these compilers:

**1. Compile once on a Mac, commit the artefact.** The compiled form is a static
file the app reads; regenerate it when the sources change.

```sh
actool --output-format human-readable-text --compile Resources \
    --target-device iphone --platform iphonesimulator \
    --minimum-deployment-target 17.0 App/Assets.xcassets
git add Resources/Assets.car
```

`xcp` picks an `Assets.car` sitting beside its `Assets.xcassets` (or a
`Main.storyboardc` beside `Main.storyboard`, or a `View.nib` beside `View.xib`) and
ships *that* instead of the
source, so the project does not even have to change.

**2. Compile on a Mac as part of the build.** A `PBXShellScriptBuildPhase` runs any
command, so a project can fetch the artefacts from a Mac over `ssh` — or a macOS
CI job can compile them and hand them to the Linux build.

**3. Let `xcp` ship what it can.** An uncompiled catalogue does not have to stop
the build: `xcp` copies each image set out as a loose file — `Sample.imageset`
becomes `Sample.png`, its 2x and 3x entries `Sample@2x.png` and `Sample@3x.png` —
and `imageNamed:` looks for exactly that when the bundle carries no `Assets.car`.
The app needs no change.

An `AppIcon.appiconset` is carried too: its images are copied out as
`AppIcon60x60@2x.png` and friends, and `Info.plist` gains a `CFBundleIcons` entry
naming `AppIcon60x60`, which is what the launcher reads when there is no
catalogue. Both paths were checked on a simulator: the app draws its image and its
icon appears on the home screen.

What is lost is the rest of a catalogue — named colours, symbol images, per-device
variant selection and rendering intents.

The writer is `xcp::assets::car`: it emits a rendition (prologue, attribute table, `MLEC`,
pixel frame) that reproduces `actool`'s own bytes for small images, and rewrites
the archive around it, which the simulator draws correctly. A whole catalogue also
needs the 16-bit key an image set is looked up by, which is still open — see
`docs/CAR.md`.

What the missing compilers cost: per-device asset variants, tinting and focus
variants, named colours and symbol images, `.xib` files
(`UIViewController(nibName:)`), shaders, data models and Core ML models. The
catalogue features are left out without a message. The others stop the build, which
names the compiler it needs, because an app missing its `default.metallib` or `.momd` is
an app that fails at runtime rather than builds smaller. A launch storyboard is no longer among them: when
no compiled one ships beside the sources, the bundle's plist gets the file-free
`UILaunchScreen` dictionary instead, so the app launches with a blank launch
screen rather than failing.

## Archiving

`xcodebuild archive` builds and packages what it produced the way a handover
expects: `Archive.xcarchive/Products/Applications/<App>.app`, a `dSYMs` directory,
and an `Info.plist` naming the app and its versions. `--ipa` also writes a
`Payload/<App>.app` zip:

```sh
xcp xcodebuild archive -project App/App.xcodeproj -target App -sdk iphoneos \
    --sdk-root .sdk-prepared \
    -archivePath build/App.xcarchive --ipa build/App.ipa
```

The zip is stored rather than deflated — no dependency, and every unarchiver
reads it — and its entries carry a fixed timestamp, so two archives of the same
build are the same bytes.

## Running on a device

Building and signing are not quite the end of the story: the app has to behave on
a current system. Two things bit the fixture, and both come from iOS, not from
`xcp`:

* **The scene lifecycle is mandatory.** An app that only implements
  `UIApplicationDelegate` is *terminated at launch* on iOS 26 and later — not
  warned about. The system evaluates it in
  `__UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption` and traps
  (`EXC_BREAKPOINT`). A working app declares `UIApplicationSceneManifest` in its
  `Info.plist` and implements `UIWindowSceneDelegate`, creating its window in
  `scene:willConnectToSession:options:`.
* **`NSLocalizedString` returns `nil` without a strings table**, so
  `label.text = NSLocalizedString(@"…", nil)` gives a blank screen rather than the
  key. Use a literal, or ship the `.lproj` the string lives in.

When something goes wrong on the device, the console says little and the crash
report says everything:

```sh
# Stream the app's output while it runs
xcrun devicectl device process launch --console --device <udid> <bundle-id>

# Pull the crash reports
xcrun devicectl device copy from --device <udid> \
    --domain-type systemCrashLogs --source . --destination ./crashes
```

The `.ips` report is JSON after the first line: `exception.type` names the signal
(`EXC_BREAKPOINT` is a trap, not a bad access) and the faulting thread's symbol
names usually say which runtime rule fired.

## Plan

What is next — a whole asset catalogue, and the rest of Interface Builder — is in
[`docs/PLAN.md`](docs/PLAN.md); the formats themselves are in
[`docs/CAR.md`](docs/CAR.md) and [`docs/STORYBOARDS.md`](docs/STORYBOARDS.md).

## Decisions

Architecture decision records live in [`docs/adr/`](docs/adr/README.md): why the
SDK is used rather than reimplemented, why the tool is in Rust, why both
project formats are read, what the compile database is for, how packaging and signing are staged, and
how verification runs.

## Development

```sh
make check      # formatting, lints, documentation and tests: what CI gates on
```

Where code goes, the lint policy and the conventions for errors, panics and
documentation are in [`docs/RUST.md`](docs/RUST.md).
