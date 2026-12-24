# Using Paron

```sh
# An iOS app, from a project file to a bundle.
export IPHONEOS_SDK=/path/to/iPhoneOS.sdk
paron sdk prepare --sdk "$IPHONEOS_SDK" --out .sdk-prepared
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos \
    --sdk-root .sdk-prepared build
#   ** BUILD SUCCEEDED **

# Inspect a project.
paron xcodebuild -project MyApp.xcodeproj -list
paron xcodebuild -project MyApp.xcodeproj -showBuildSettings

# Change a build setting for one build, as with xcodebuild.
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos \
    build CODE_SIGNING_ALLOWED=NO IPHONEOS_DEPLOYMENT_TARGET=17.0

# Read an SDK, or compare two releases.
paron sdk inventory --sdk "$IPHONEOS_SDK" --frameworks UIKit,Foundation --out sdk.json
paron sdk diff old.json sdk.json
```

Without `-sdk`, `paron` builds for the host — useful for tools and for trying the
project model out on a Linux binary.

## Build an iOS app

Point `paron` at the SDK from your Xcode installation; the stubs are prepared for
the linker that is available, and the build ends with an installable bundle:

```sh
export IPHONEOS_SDK=/Applications/Xcode.app/Contents/Developer/Platforms/\
iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk

make ios-app
#   prepared .../iPhoneOS.sdk (678 stub file(s) rewritten) at .sdk-prepared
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
paron xcodebuild -project <project>.xcodeproj -target <Target> -sdk iphoneos build
```

`-sdk iphoneos` looks for the SDK in `--sdk-root`, then `$IPHONEOS_SDK`, then an
Xcode installation, and fails with a clear error when there is none. Without
`-sdk`, `paron` builds for the host, which is how the Linux fixtures run.

On Linux, the app is in `.build/Build/Products/Debug-iphoneos`, beside the project, and
[Swift Build](SWIFT_BUILD.md) makes it. On a Mac the old engine does, and the app is in
`.build/<Target>`. `-derivedDataPath` is another folder for all results.

A workspace needs a scheme:

```sh
paron xcodebuild -workspace MyApp.xcworkspace -list
paron xcodebuild -workspace MyApp.xcworkspace -scheme MyApp \
    -destination 'generic/platform=iOS' build
```

## The Swift toolchain

**Swift needs a toolchain of the SDK's own version** — 6.4.2 for an Xcode 27 SDK.
It does *not* have to be Apple's build: an open-source 6.4.2
(`Apple Swift version 6.4.2 (swift-6.4.2-RELEASE)`, installed with `swiftly`)
compiles, links and runs an app against the 27.2 SDK, verified on a Mac and in the
simulator. On Linux, 6.4.4 from swift.org does the same, and `paron` adds what that toolchain
does not have for iOS, such as the macros of SwiftUI and SwiftData ([`SWIFT.md`](SWIFT.md)).
A different major or minor version is refused before anything compiles. On a Mac,
Xcode's own compiler is a match:

```sh
PATH=$(dirname "$(xcrun -f swiftc)"):$PATH make ios-swift-app
```

`SWIFT_RESOURCE_DIR` is only an override; a compiler finds the SDK's modules and
`SwiftShims` through `-sdk`.

## Project formats

**Both project formats** are read: `.pbxproj` and the newer `.xcproj` JSON
(`project.xcproj` inside the `.xcodeproj`), which shares the same object model.
`paron project convert` writes a project in the new format. `-scheme` reads the
scheme document (shared or personal), so a scheme's name need not match a
target's; the libraries and frameworks that a target uses are built first.
A part of the project that `paron` cannot build stops the build or gives a warning
([`LIMITATIONS.md`](LIMITATIONS.md#parts-of-a-project)).

## Running in the simulator

The simulator is a separate platform to the linker, and the bundle has to say so:

```sh
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphonesimulator build
xcrun simctl install booted MyApp.app
xcrun simctl launch booted com.example.myapp
```

`-sdk iphonesimulator` finds the simulator SDK (`$IPHONESIMULATOR_SDK` or Xcode),
targets `arm64-apple-ios<version>-simulator`, and links with
`-platform_version ios-simulator`. The bundle records `CFBundleSupportedPlatforms`,
`MinimumOSVersion` and `UIDeviceFamily`, which a launcher checks before it will
run anything — without them the app installs and then refuses to start.

## Running tests

```sh
paron test --project MyApp.xcodeproj --target MyAppTests
#   Test Case '-[GreetingTests testAddition]' passed (0.001 seconds).
#   3 test(s) executed, 1 failed.
```

A unit-test target is built as a `.xctest` bundle (linked with `-bundle
-undefined dynamic_lookup`, since a test bundle has no entry point and resolves
its host's symbols when loaded) and handed to the platform's own `xctest` agent in
the simulator. The exit code is 1 when a test fails or when nothing ran. A
build that fails first exits with `xcodebuild`'s code (65).

Linux builds the bundle too, but has no simulator to run it
([`SWIFT_BUILD.md`](SWIFT_BUILD.md#tests)).

## Archiving

`xcodebuild archive` builds and packages what it produced the way a handover
expects: `Archive.xcarchive/Products/Applications/<App>.app`, a `dSYMs` directory,
and an `Info.plist` naming the app and its versions. `--ipa` also writes a
`Payload/<App>.app` zip:

```sh
paron xcodebuild archive -project App/App.xcodeproj -target App -sdk iphoneos \
    --sdk-root .sdk-prepared \
    -archivePath build/App.xcarchive --ipa build/App.ipa
```

The zip is stored rather than deflated — no dependency, and every unarchiver
reads it — and its entries carry a fixed timestamp, so two archives of the same
build are the same bytes.

On Linux, the archive has the files that Xcode puts in it
([`SWIFT_BUILD.md`](SWIFT_BUILD.md#signatures-and-archives)).
