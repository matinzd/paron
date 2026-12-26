# Using Paron

```sh
# An iOS app on Linux, from a project file to a bundle.
paron sdk pack                            # on a Mac: makes ios-sdk-27.2.tar.gz
paron sdk install ios-sdk-27.2.tar.gz     # on Linux, once
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos build
#   ** BUILD SUCCEEDED **

# Inspect a project.
paron xcodebuild -project MyApp.xcodeproj -list
paron xcodebuild -project MyApp.xcodeproj -showBuildSettings

# Change a build setting for one build, as with xcodebuild.
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos \
    build CODE_SIGNING_ALLOWED=NO IPHONEOS_DEPLOYMENT_TARGET=17.0

# Read an SDK, or compare two releases.
paron sdk inventory --sdk ~/.local/share/paron/sdks/iPhoneOS.sdk --frameworks UIKit,Foundation --out sdk.json
paron sdk diff old.json sdk.json
```

Without `-sdk` and `-destination`, the project chooses the platform.

## Build an iOS app

This is for Linux. `paron` needs [Swift Build](SWIFT_BUILD.md#get-swift-build), a
[Swift toolchain](#the-swift-toolchain), `lld-21`, `llvm-21` and the SDK from your Xcode
installation; `paron doctor` says what is missing. `paron sdk pack` and `paron sdk install` bring the
SDK from a Mac ([`SDK.md`](SDK.md#from-a-mac-to-linux)).

`make ios-app` does it for one of our examples, an ordinary UIKit app:

```
HelloIOSObjC.app/
  HelloIOSObjC     Mach-O 64-bit arm64 executable
  Info.plist       CFBundleIdentifier = com.example.hello-ios-objc, version 1.0 (1)
  greeting.txt     from the target's Copy Bundle Resources phase
```

`-sdk iphoneos` looks for the SDK in `--sdk-root`, then in `$IPHONEOS_SDK`, then for the one that
`paron sdk install` put in place, and fails with a clear error when there is none.

The app is in `.build/Build/Products/<configuration>-iphoneos`, beside the project, for example
`Debug-iphoneos`. Without `-configuration`, that is the one of the scheme or the default of the
project. `-derivedDataPath` is another folder for all results.

A workspace needs a scheme:

```sh
paron xcodebuild -workspace MyApp.xcworkspace -list
paron xcodebuild -workspace MyApp.xcworkspace -scheme MyApp \
    -destination 'generic/platform=iOS' build
```

## Check a project first

`paron check` reads a project and lists what `paron` does not support in it, all at once. It takes the
options of `paron xcodebuild`, builds nothing, changes no file, and needs no SDK and no Swift Build:

```sh
paron check -project MyApp.xcodeproj -scheme MyApp
# MyApp (Debug) with paron 0.1.0, without Xcode
#
# These stop the build:
#
# * MyApp/Main.storyboard: <arView> is not supported yet
# * MyApp/Sleep.mlmodel needs `coremlc`, which produces a .mlmodelc (in target 'MyApp')
```

The report has two lists: what stops a build, and what gives a warning. Its paths start at the
folder of the project, so you can put it in an issue. The exit code is 65 when something stops the
build, and 0 when nothing does. The check uses the code of a build for the storyboards, the
catalogues, the settings, the pods and the scripts, for the targets that this build needs.

It does not look at everything:

* **The code is not compiled.** The compilers can still find errors, such as
  [a macro that is missing](SWIFT.md#the-macros).
* **Swift packages are not downloaded.** The report says so when the project has some.
* **A part of a storyboard that is not supported can hide another one** inside it. That one shows
  after the first is gone.
* **The computer is not checked.** `paron doctor` does that.

On a Mac, the report is about a build with Swift Build, as on Linux. Xcode has none of these limits.

## On a Mac

`build`, `archive` and `-showBuildSettings` call the `xcodebuild` of Xcode with the same arguments,
so an app is the one that Xcode builds. `paron test` builds the same way. The products go into the same folder as on
Linux. A few options are different:

* `--sdk-root`, `--identity`, `--profile` and `--certificate-chain` stop with an error. Xcode uses its
  own SDK, and signs with the keychain and the settings of the project.
* `--team` becomes the setting `DEVELOPMENT_TEAM`.
* `archive` needs `-scheme`, as with Xcode. `--ipa` works too.

`-list` and `clean` are the work of `paron` itself, as on Linux. With
[Swift Build](SWIFT_BUILD.md) beside `paron` or in `PARON_SWIFT_BUILD`, so is everything else.

## The Swift toolchain

**Swift needs a toolchain of the SDK's own version** — 6.4.2 for an Xcode 27 SDK.
It does *not* have to be Apple's build: an open-source 6.4.2
(`Apple Swift version 6.4.2 (swift-6.4.2-RELEASE)`, installed with `swiftly`)
compiles, links and runs an app against the 27.2 SDK. On Linux, 6.4.4 from swift.org does the same, and `paron` adds what that toolchain
does not have for iOS, such as the macros of SwiftUI and SwiftData ([`SWIFT.md`](SWIFT.md)).
A different major or minor version is refused before anything compiles.

## Project formats

**Both project formats** are read: `project.pbxproj` and the newer `project.xcproj`
of Xcode 27, inside the `.xcodeproj`. A project with both is an error, as in Xcode.
A key or a kind that `paron` does not know stops the build with its name and its
place in the file. `-scheme` reads the
scheme document (shared or personal), so a scheme's name need not match a
target's; the libraries, frameworks and extensions that a target uses are built first.
A part of the project that `paron` cannot build stops the build or gives a warning
([`LIMITATIONS.md`](LIMITATIONS.md#parts-of-a-project)).

## Running in the simulator

```sh
paron xcodebuild -project MyApp.xcodeproj -target MyApp -configuration Debug \
    -sdk iphonesimulator build
xcrun simctl install booted .build/Build/Products/Debug-iphonesimulator/MyApp.app
xcrun simctl launch booted com.example.myapp
```

On Linux, `-sdk iphonesimulator` takes the SDK in `$IPHONESIMULATOR_SDK`, or the one of
`paron sdk install`. Copy the app to a Mac to run it.

## Running tests

```sh
paron test --project MyApp.xcodeproj --target MyAppTests
#   Test Case '-[GreetingTests testAddition]' passed (0.001 seconds).
#   3 test(s) executed, 1 failed.
```

A unit-test target is built as a `.xctest` bundle and handed to the platform's own `xctest` agent in
the simulator. The exit code is 1 when a test fails or when nothing ran. A
build that fails first exits with `xcodebuild`'s code (65).

Linux builds the bundle too, but has no simulator to run it
([`SWIFT_BUILD.md`](SWIFT_BUILD.md#tests)).

## Archiving

`xcodebuild archive` makes the same archive as Xcode
([`SWIFT_BUILD.md`](SWIFT_BUILD.md#signatures-and-archives)): `Archive.xcarchive/Products/Applications/<App>.app`, a `dSYMs` directory,
and an `Info.plist` naming the app and its versions. `--ipa` also writes a
`Payload/<App>.app` zip:

```sh
paron xcodebuild archive -project App/App.xcodeproj -scheme App \
    -destination 'generic/platform=iOS' \
    -archivePath build/App.xcarchive --ipa build/App.ipa
```

The zip is stored rather than deflated — no dependency, and every unarchiver
reads it — and its entries carry a fixed timestamp, so two archives of the same
build are the same bytes.
