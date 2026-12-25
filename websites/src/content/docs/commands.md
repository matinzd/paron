---
title: Commands
description: Every command, option and environment variable.
order: 80
group: Reference
contents: true
---

| Command | What it does |
| --- | --- |
| `paron doctor` | Says if this machine can build an iOS app |
| `paron xcodebuild` | Builds, cleans, archives, and shows a project |
| `paron test` | Builds a unit test bundle and runs it |
| `paron resources` | Lists what a target ships, and what needs a compiler |
| `paron sdk prepare` | Copies an SDK so that the linker on Linux can read it |
| `paron sdk inventory` | Writes the classes and methods of an SDK as JSON |
| `paron sdk diff` | Compares two inventories. The exit code is 1 when they differ |
| `paron project convert` | Writes a project in the newer `.xcproj` format |
| `paron storyboard compile` | Compiles one storyboard |
| `paron nib` | Shows a compiled nib |

## xcodebuild

The action is `build`, `clean` or `archive`. Without one, Paron builds. An option that is not in this table stops the command.

| Option | What it does |
| --- | --- |
| `-project <path>` | The project |
| `-workspace <path>` | A workspace, in the place of a project. It needs `-scheme`, and builds on Linux only |
| `-target <name>` | The target. Not needed when the project has only one |
| `-scheme <name>` | Builds the targets of a scheme |
| `-configuration <name>` | The configuration. Without it, Paron takes the one of the scheme, or the default of the project |
| `-sdk <name>` | `iphoneos` or `iphonesimulator`. Without it, the project chooses on Linux, and on a Mac the build is for the Mac |
| `-derivedDataPath <path>` | The folder for all results. The default is `.build` beside the project |
| `-archivePath <path>` | The folder for the archive |
| `-list` | Lists targets, configurations and schemes |
| `-showBuildSettings` | Prints the build settings |
| `-quiet` | Prints less |
| `-version` | Prints the version of Paron |
| `-destination <text>` | The platform, together with `-scheme`: `'generic/platform=iOS Simulator'`. The other parts have no effect, with a warning |
| `NAME=value` | Changes a build setting for this build |

### Options that only Paron has

Apple's `xcodebuild` does not have these.

| Option | What it does |
| --- | --- |
| `--sdk-root <path>` | The SDK folder. It wins over `IPHONEOS_SDK` |
| `--engine <name>` | `swift-build` or `paron`. On Linux, Paron builds iOS apps with [Swift Build](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md), the engine inside Xcode. On a Mac it builds with its own engine |
| `--identity <p12>[:password]` | The certificate and key to sign with |
| `--certificate-chain <pem>` | The certificates that issued yours |
| `--profile <file>` | The provisioning profile |
| `--team <id>` | The team, to choose a profile |
| `--ipa <file>` | Also writes an `.ipa` file, with `archive` |

## Exit codes

They are the codes of `xcodebuild`.

| Code | Meaning |
| ---: | --- |
| 0 | It worked |
| 64 | An option is wrong or not supported |
| 65 | The build failed |
| 66 | No project |
| 70 | Paron does not build for the platform of `-destination` |
| 74 | The project cannot be read |

## Environment variables

| Variable | What it does |
| --- | --- |
| `IPHONEOS_SDK` | The SDK for devices |
| `IPHONESIMULATOR_SDK` | The SDK for the simulator |
| `PARON_IDENTITY` | The same as `--identity` |
| `PARON_LD64_LLD` | On Linux, the folder with the `ld64.lld` to use |
| `PARON_SWIFT_BUILD` | The folder with Swift Build, when it is not beside `paron` |
| `PARON_SKIP_SCRIPTS` | When set, the shell scripts of the project do not run |
| `PARON_IGNORE_UNCOMPILED_SOURCES` | When set, the build goes on without sources that need a compiler of Apple, such as Metal |
| `PARON_COPY_UNCOMPILED_RESOURCES` | When set, such resources are copied as they are |

The last three work with the engine of Paron only. The last two can give an app that fails when it runs.
