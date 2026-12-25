<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/paron-readme-dark.svg">
  <img src="docs/images/paron-readme-light.svg" alt="Paron" width="320">
</picture>

# Paron: build iOS apps from Xcode projects, on Linux and macOS

Paron builds iOS apps from Xcode projects on Linux. It reads the project and builds it with
[Swift Build](docs/SWIFT_BUILD.md), the open source engine inside Xcode. It does the work of the
tools that only a Mac has: it compiles storyboards and images, links against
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

Requires Rust, and for iOS builds an iOS SDK from an Xcode installation. A Mac with Xcode
has the rest; Linux also needs [Swift Build](docs/SWIFT_BUILD.md#get-swift-build), clang and swiftc,
`lld-21` and `llvm-21`. Signing with an identity also needs `openssl`, and remote Swift packages need
`git`.

```sh
paron doctor    # is this machine ready? (toolchain, linker, SDK, signing)
make            # build the tool
make test       # the test suite
make ios-app    # on Linux: an example app, against $IPHONEOS_SDK
make docker-test   # the suite inside the Linux container
make docker-shell  # a shell on a fresh copy of the tree in the container
```

The container image is `docker/Dockerfile.linux-build`.

Build an app on Linux:

```sh
export IPHONEOS_SDK=/path/to/iPhoneOS.sdk
paron sdk prepare --sdk "$IPHONEOS_SDK" --out .sdk-prepared
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos \
    --sdk-root .sdk-prepared build
#   ** BUILD SUCCEEDED **
```

## Documentation

| To do this | Read |
| --- | --- |
| See what works | [`FEATURES.md`](docs/FEATURES.md) |
| See how much of Apple's tools is covered | [`COVERAGE.md`](docs/COVERAGE.md) |
| See what does not work | [`LIMITATIONS.md`](docs/LIMITATIONS.md) |
| Build, test, archive, and run in the simulator | [`USAGE.md`](docs/USAGE.md) |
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

[MIT](LICENSE). The files in `.claude/skills/rust-skills` have [their own](.claude/skills/rust-skills/LICENSE).
