<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/paron-readme-dark.svg">
  <img src="docs/images/paron-readme-light.svg" alt="Paron" width="320">
</picture>

# Paron: a cross-platform, Xcode-compatible build tool

Paron is a cross-platform, Xcode-compatible build tool. It reads your Xcode project and
builds your iOS app with [Swift Build](docs/SWIFT_BUILD.md), the open source engine inside Xcode. It
does the work of the tools that only a Mac has: it compiles storyboards and images, links against
**Apple's own SDK stubs**, and signs. The app then runs on a
device, using Apple's frameworks — nothing about the SDK is reimplemented, so anything an
app imports is available.

The command is `paron`. The name comes from *päron*, the Swedish word for pear.

On Linux, nothing here wraps Xcode or Apple's binaries. The toolchain (clang, swiftc,
`ld64.lld`) is open source; the SDK comes from the user's own Xcode installation. On a Mac,
`paron xcodebuild` calls the `xcodebuild` of Xcode, so the same commands work on both. The
reasoning is recorded in [ADR 2](docs/adr/0002-build-with-apples-sdk.md) and
[ADR 10](docs/adr/0010-build-with-swift-build.md).

It builds apps from Xcode projects, with Swift, Objective-C, Swift packages, string
catalogues, simple storyboards and images. It signs them with an Apple Development
certificate, and they run on an iPhone and in the simulator. It is not a full replacement
for Xcode: read the [known limitations](docs/LIMITATIONS.md) first.

The iOS SDK is Apple's, and Apple's terms restrict its use. Read
[Apple's SDK and names](docs/APPLE.md) before you start. Paron is an independent project
and has not been authorized, sponsored, or otherwise approved by Apple Inc.

## Quick start

The [install guide](https://paron.dev/docs/install/) has the command that installs the pre-release
for Linux or macOS, and says what else a computer needs. Then `paron doctor` says if it is ready.

Build an app on Linux:

```sh
paron sdk pack                       # on a Mac: makes one file, ios-sdk-….tar.gz
paron sdk install ios-sdk-*.tar.gz   # on Linux, once
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos build
#   ** BUILD SUCCEEDED **
```

To work on Paron itself, you need Rust, and on Linux also
[Swift Build](docs/SWIFT_BUILD.md#get-swift-build):

```sh
make            # build the tool
make test       # the test suite
make ios-app    # on Linux: an example app, against $IPHONEOS_SDK
make docker-test   # the suite inside the Linux container
make docker-shell  # a shell on a fresh copy of the tree in the container
```

The container image is `docker/Dockerfile.linux-build`.

## Documentation

| To do this | Read |
| --- | --- |
| See what works | [`FEATURES.md`](docs/FEATURES.md) |
| See how much of Apple's tools is covered | [`COVERAGE.md`](docs/COVERAGE.md) |
| See what does not work | [`LIMITATIONS.md`](docs/LIMITATIONS.md) |
| Install Paron and the iOS SDK | the [install guide](https://paron.dev/docs/install/) |
| Build an app, or check a project first | [`BUILD.md`](docs/BUILD.md) |
| Run in the simulator, and run tests | [`SIMULATOR.md`](docs/SIMULATOR.md) |
| Archive an app | [`ARCHIVE.md`](docs/ARCHIVE.md) |
| Look up a command, an option or an exit code | [`COMMANDS.md`](docs/COMMANDS.md) |
| Sign, install and run on a device | [`DEVICE.md`](docs/DEVICE.md) |
| Build Swift apps on Linux | [`SWIFT.md`](docs/SWIFT.md) |
| Use asset catalogues and storyboards | [`ASSETS.md`](docs/ASSETS.md) |
| List or compare what an SDK has | [`SDK.md`](docs/SDK.md) |
| Know what Apple's terms and names mean here | [`APPLE.md`](docs/APPLE.md) |
| Learn how it is built | [`DESIGN.md`](docs/DESIGN.md), and the [decisions](docs/adr/README.md) |
| Learn the file formats | [`CAR.md`](docs/CAR.md), [`STORYBOARDS.md`](docs/STORYBOARDS.md) |
| Know the engine, Swift Build | [`SWIFT_BUILD.md`](docs/SWIFT_BUILD.md) |
| See what is next | [`PLAN.md`](docs/PLAN.md) |
| Change the code | [`RUST.md`](docs/RUST.md) |

`make check` runs what CI runs: formatting, lints, documentation and tests.

## Licence

[MIT](LICENSE). These files have their own:

* `.claude/skills/rust-skills`: [MIT](.claude/skills/rust-skills/LICENSE).
* `cxx`, `compatibility` and `macros/FoundationMacros` in `crates/paron/src/swift`, from the Swift project: [Apache 2.0 with the Runtime Library Exception](crates/paron/src/swift/cxx/LICENSE.txt).
* `complex` in the same folder, from LLVM: [Apache 2.0 with the LLVM Exceptions](crates/paron/src/swift/complex/LICENSE.txt).
* `docker/swift-build`, with changes to Swift Build: [Apache 2.0 with the Runtime Library Exception](docker/swift-build/LICENSE.txt).
* The fonts in `crates/vector/fonts`: [the licence of Foxit](crates/vector/fonts/LICENSE_FOXIT). The fonts of the website: [the Open Font License](websites/public/fonts), one file for each.
