# Paron: design

## Goal

Build real iOS apps on a Linux machine, as Xcode does. The engine is the one of Xcode, which
Apple has open ([ADR 10](adr/0010-build-with-swift-build.md)). `paron` reads the project, and does
the work of the tools that only a Mac has. The SDK is used as shipped,
cross-compiled against and linked into an app that calls Apple's frameworks on the
device ([ADR 2](adr/0002-build-with-apples-sdk.md)).

## Pipeline

| Stage | Who does it | What happens |
|---|---|---|
| 1. Project | `paron` | `.pbxproj` or `.xcproj`, workspaces and Swift packages become one description, as `xcodebuild -dumpPIF` writes it |
| 2. Plan | Swift Build | Settings, build rules, the order of the targets and the arguments of each tool |
| 3. Compile | clang and swiftc | `arm64-apple-ios` triples, with the SDK as sysroot and the macros of `paron` |
| 4. Resources | `paron`, called as `ibtool`, `actool` and others | Storyboards, xibs, asset and string catalogues (what is refused is in [`LIMITATIONS.md`](LIMITATIONS.md)) |
| 5. Link | `ld64.lld`, called by `paron` as `ld` | Against the stubs of the SDK |
| 6. Package | Swift Build | `<Name>.app`: executable, processed `Info.plist`, resources, scripts |
| 7. Sign | `paron`, called as `codesign` | Ad-hoc or with an Apple identity ([ADR 7](adr/0007-package-and-sign-the-app.md)) |
| 8. Install | `devicectl` or `ideviceinstaller` | `paron` has no install command |

On a Mac, `paron xcodebuild` calls Apple's `xcodebuild` to build, to archive and to show the build
settings, unless it finds Swift Build or `PARON_SWIFT_BUILD` names one.

## What we measured on the source machine (macOS 27.2, Xcode 27.2)

| Component | Finding |
|---|---|
| `xcodebuild` | 101 KB shim; the real build system lives in `IDEFoundation.framework` (10 MB) + `DevToolsCore`/`DevToolsSupport` |
| `iPhoneOS.sdk` | 83 MB of headers, module maps and `.tbd` stubs — small enough to use directly as a sysroot |
| SDK stubs | list `arm64e-ios, arm64e.x1-ios`; linkers reject the second spelling |
| Swift interfaces | built by Apple Swift 6.4.2; a 6.2 toolchain cannot parse them |

## Project file formats

Both formats are read. `.pbxproj` is a NeXTSTEP or XML or binary property list of objects. `.xcproj`
is JSON of another shape, with comments and extra commas, for which Apple has
[a description](https://github.com/apple/xcode-project-format). `paron` turns it into the same
objects, so everything after that is shared ([ADR 4](adr/0004-read-both-project-formats.md)).

## Architecture

```
   paron xcodebuild ── project → description (PIF) ──┐
                                                     ↓
                                                Swift Build ── clang, swiftc
                                                     ↓
   paron as ibtool, actool, ld, codesign, … ←── toolchain folder
                                                     ↓
                      <Name>.app  →  devicectl / ideviceinstaller  →  device
```

`paron` is one program. Started as `paron xcodebuild`, it writes the description, starts Swift Build
and prints its messages as `xcodebuild` does. Swift Build then starts it again under the names of
Apple's tools, for the work that only they do on a Mac. [`SWIFT_BUILD.md`](SWIFT_BUILD.md) has the
details.

## Toolchain

Open source: clang, swiftc and the package manager from the Swift toolchain, `ld64.lld` for
Mach-O linking, the tools of `llvm-21`, and Swift Build with
[five small changes](SWIFT_BUILD.md#our-changes). Two more programs run when a project needs them:
`openssl` to sign with an identity or read a provisioning profile, and `git` to fetch a remote Swift
package. The SDK comes from the user's Xcode installation; `paron` never
ships or redistributes it.

## `xcodebuild`-compatible front end

`paron xcodebuild` accepts the flags build scripts already pass — `-project`,
`-workspace`, `-target`, `-scheme`, `-configuration`, `-sdk`, `-derivedDataPath`, `-archivePath`,
`-list`, `-showBuildSettings`, `-version`, `-quiet`, `build`, `clean`, `archive` —
and prints `** BUILD SUCCEEDED **` / `** BUILD FAILED **`. The platform of `-destination`
chooses the SDK, as with Xcode only together with `-scheme`; a warning names the parts that `paron`
does not use, such as the name of a simulator. Without `-configuration`, the scheme
names the configuration of the action, or the project its default. A build setting such as `CODE_SIGNING_ALLOWED=NO` is stronger than the
project's, in each target of the build.

It exits with `xcodebuild`'s own codes, measured against Xcode 27.2:

| Code | When |
|---|---|
| 0 | success |
| 64 | a bad option, an option with no value, or an SDK that `paron` does not build for |
| 65 | an unknown action, target or scheme, or a build that failed |
| 66 | no project given, or one that does not exist |
| 70 | a platform in `-destination` that `paron` does not build for, or an archive that cannot be written |
| 74 | a project that cannot be read or parsed |
| 75 | an archive that a script before or after the build stopped |

## What is next

[`docs/PLAN.md`](PLAN.md) holds the backlog. What is left is mostly resource
compilation: the rest of asset catalogues, and the parts of Interface Builder files that
are refused today.

## Testing

Every feature lands with a test that asserts an observable artefact
([ADR 9](adr/0009-every-feature-lands-with-a-test.md)): the description of a project
against the one of Xcode, a nib against the one of `ibtool`, the files of an app against those
that Xcode gives it, the entitlements and the signature. Verification runs on
Linux in a container ([ADR 8](adr/0008-verification-runs-on-linux-in-a-container.md)).

The authoritative check for the pipeline is `codesign` on a Mac, applied to a
bundle produced by `paron`.
