# Paron: design

## Goal

Build real iOS apps on a Linux machine. The build system is reimplemented from the
project formats Xcode writes; the SDK is **not** — it is used as shipped,
cross-compiled against and linked into an app that calls Apple's frameworks on the
device ([ADR 2](adr/0002-build-with-apples-sdk.md)).

## Pipeline

| Stage | What it does | Status |
|---|---|---|
| 1. Project | `.pbxproj` or `.xcproj` → object model, settings resolution, source and resource resolution, `compile_commands.json` | done |
| 2. Cross-compile | `arm64-apple-ios` triples, SDK as sysroot, `ld64.lld`, stub preparation | done |
| 3. Package | `<Name>.app`: executable, processed `Info.plist`, resources (what is refused is in [`LIMITATIONS.md`](LIMITATIONS.md)) | done |
| 4. Sign | ad-hoc or with an Apple identity: `_CodeSignature/CodeResources`, code directory sealing `Info.plist`, resources and entitlements | done |
| 5. Install | hand the bundle to a device, with `devicectl` or `ideviceinstaller`; `paron` has no install command | done, outside `paron` |

Each stage produces an artefact that can be inspected on its own, which is how
every stage is tested: the compile database, the Mach-O, the bundle, the
signature.

## What we measured on the source machine (macOS 27.2, Xcode 27.2)

| Component | Finding |
|---|---|
| `xcodebuild` | 101 KB shim; the real build system lives in `IDEFoundation.framework` (10 MB) + `DevToolsCore`/`DevToolsSupport` |
| `iPhoneOS.sdk` | 83 MB of headers, module maps and `.tbd` stubs — small enough to use directly as a sysroot |
| SDK stubs | list `arm64e-ios, arm64e.x1-ios`; linkers reject the second spelling |
| Swift interfaces | built by Apple Swift 6.4.2; a 6.2 toolchain cannot parse them |

## Project file formats

Both formats are read, because they carry the same object model: `.pbxproj` is a
NeXTSTEP or XML or binary property list, and `.xcproj` is JSON with the same keys
([ADR 4](adr/0004-read-both-project-formats.md)); `paron project convert` writes the
newer one.

## Architecture

```
   ┌────────────── paron (Rust) ──────────────┐
   │ project → settings → compile database    │
   │            ↓                             │
   │ parallel executor ── clang / swiftc      │
   │            ↓                             │
   │ linker (ld64.lld) ── SDK stubs           │
   │            ↓                             │
   │ package ── sign                          │
   └──────────────────────────────────────────┘
              ↓
        <Name>.app  →  devicectl / ideviceinstaller  →  device
```

`paron` is the only program. It reads the project, computes a compile database
([ADR 5](adr/0005-compile-database-between-resolve-and-build.md)), writes it to
`<build dir>/<target>/compile_commands.json`, runs its commands with the
compilers in parallel through argv prefixes
([ADR 6](adr/0006-toolchain-as-argv-prefixes.md)), links against the SDK with
`ld64.lld`, assembles the bundle and seals it
([ADR 7](adr/0007-package-and-sign-the-app.md)).

## Toolchain

Open source, used as-is: clang and swiftc from the Swift toolchain, `ld64.lld` for
Mach-O linking. Three more programs run when a project needs them: `ar` for static
libraries, `openssl` to sign with an identity or read a provisioning profile, and
`git` to fetch a remote Swift package. A project's own script phases run with
`/bin/sh`. The SDK comes from the user's Xcode installation; `paron` never
ships or redistributes it.

## `xcodebuild`-compatible front end

`paron xcodebuild` accepts the flags build scripts already pass — `-project`,
`-workspace`, `-target`, `-scheme`, `-configuration`, `-sdk`, `-derivedDataPath`, `-archivePath`,
`-list`, `-showBuildSettings`, `-version`, `-quiet`, `build`, `clean`, `archive` —
and prints `** BUILD SUCCEEDED **` / `** BUILD FAILED **`. The platform of `-destination`
chooses the SDK, as with Xcode only together with `-scheme`; a warning names the parts that `paron`
does not use, such as the name of a simulator. Without `-configuration`, the scheme
names the configuration of the action, or the project its default. A build setting such as `CODE_SIGNING_ALLOWED=NO` is stronger than the
project's, in each target of the build. On Linux,
[Swift Build](SWIFT_BUILD.md) builds iOS apps, and `--engine paron` chooses the old engine.

It exits with `xcodebuild`'s own codes, measured against Xcode 27.2:

| Code | When |
|---|---|
| 0 | success |
| 64 | a bad option, an option with no value, or an SDK that is not there |
| 65 | an unknown action, target or scheme, or a build that failed |
| 66 | no project given, or one that does not exist |
| 70 | a platform in `-destination` that `paron` does not build for |
| 74 | a project that cannot be read or parsed |

## What is next

[`docs/PLAN.md`](PLAN.md) holds the backlog. What is left is mostly resource
compilation: the rest of asset catalogues, and the parts of Interface Builder files that
are refused today.

## Testing

Every feature lands with a test that asserts an observable artefact
([ADR 9](adr/0009-every-feature-lands-with-a-test.md)). Commands are inspected as
argv, artefacts as files: the compile database, the Mach-O header and load
commands, the bundle layout, the `Info.plist`, the signature. Verification runs on
Linux in a container ([ADR 8](adr/0008-verification-runs-on-linux-in-a-container.md)).

The authoritative check for the pipeline is `codesign` on a Mac, applied to a
bundle produced by `paron`.
