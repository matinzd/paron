# Commands

Every command, option and environment variable of Paron.

| Command | What it does |
| --- | --- |
| `paron doctor` | Says if this machine can build an iOS app |
| `paron check` | Lists what a project has that stops a build or gives a warning. It takes the options of `paron xcodebuild` |
| `paron xcodebuild` | Builds, cleans, archives, and shows a project |
| `paron test` | Builds a unit test bundle and runs it |
| `paron resources` | Lists what a target ships, and what needs a compiler |
| `paron sdk pack` | On a Mac, writes the iOS SDKs of Xcode to one file |
| `paron sdk install <file>` | On Linux, installs the SDKs of that file |
| `paron sdk prepare` | Copies an SDK so that the linker on Linux can read it |
| `paron sdk inventory` | Writes the classes and methods of an SDK as JSON |
| `paron sdk diff` | Compares two inventories. The exit code is 1 when they differ |
| `paron storyboard compile` | Compiles one storyboard |
| `paron nib` | Shows a compiled nib |

## xcodebuild

The action is `build`, `clean` or `archive`. Without one, Paron builds. An option that is not in this table stops the command.

| Option | What it does |
| --- | --- |
| `-project <path>` | The project |
| `-workspace <path>` | A workspace, in the place of a project. It needs `-scheme` |
| `-target <name>` | The target. Not needed when the project has only one |
| `-scheme <name>` | Builds the targets of a scheme |
| `-configuration <name>` | The configuration. Without it, Paron takes the one of the scheme, or the default of the project. A project that does not have the name takes its own default, as with Xcode. Packages keep the name with `-scheme`, so an app without the name does not find them. With `-target`, such a name, or none, builds packages as `Release`, so the app finds them only when its default is `Release`. A warning names the option that is right for both |
| `-sdk <name>` | `iphoneos` or `iphonesimulator`. Without it, the project chooses |
| `-derivedDataPath <path>` | The folder for all results. The default is `.build` beside the project |
| `-archivePath <path>` | The folder for the archive |
| `-list` | Lists targets, configurations and schemes |
| `-showBuildSettings` | Prints the build settings |
| `-quiet` | Prints less |
| `-skipMacroValidation`, `-skipPackagePluginValidation`, `-parallelizeTargets` | Paron works like this anyway |
| `-disableAutomaticPackageResolution`, `-onlyUsePackageVersionsFromResolvedFile` | No effect, with a warning |
| `-IDEPackageSupportDisableManifestSandbox=YES` | Linux has no sandbox for packages. With Swift Build on a Mac: no effect, with a warning |
| `-IDEPackageSupportDisablePluginExecutionSandbox=YES` | Linux has no sandbox for packages. With Swift Build on a Mac: no effect, with a warning |
| `-version` | Prints the version of Paron. As the tool `xcodebuild` of `paron tools`, it prints the version of the Xcode that the SDK comes from |
| `-create-xcframework` | Makes an XCFramework of `-framework <path>`, or of `-library <path>` with `-headers <path>`, at `-output <path>`. `-allow-internal-distribution` keeps the compiled Swift modules. `-debug-symbols` and `-archive` are refused |
| `-destination <text>` | The platform, together with `-scheme`: `'generic/platform=iOS Simulator'`. The other parts have no effect, with a warning |
| `NAME=value` | Changes a build setting for this build |
| `NAME=value` with a `-` before the name | Another preference of Xcode. No effect, with a warning |

### Options that only Paron has

Apple's `xcodebuild` does not have these. On a Mac, only `--team` and `--ipa` work: Xcode uses its own SDK, and signs with your keychain.

| Option | What it does |
| --- | --- |
| `--sdk-root <path>` | The SDK folder. It wins over `IPHONEOS_SDK`. A folder that is not an SDK stops the build |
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
| 65 | The build failed, or `paron check` found something that stops it |
| 66 | No project |
| 70 | Paron does not build for the platform of `-destination`, or an archive cannot be written |
| 74 | The project cannot be read |
| 75 | A script of the scheme, before or after the build, stopped an archive |

## Environment variables

| Variable | What it does |
| --- | --- |
| `DEVELOPER_DIR` | On a Mac, the `Contents/Developer` folder of the Xcode to use, as with the tools of Apple |
| `IPHONEOS_SDK` | The SDK for devices, in place of the one that `paron sdk install` installed. A folder that is not an SDK stops the build |
| `IPHONESIMULATOR_SDK` | The same for the simulator |
| `PARON_IDENTITY` | The same as `--identity` |
| `PARON_LD64_LLD` | On Linux, the folder with the `ld64.lld` to use |
| `PARON_SWIFT_BUILD` | The folder with Swift Build, when it is not beside `paron` |
| `XDG_CACHE_HOME` | The folder for the macros that Paron compiled, in the place of `~/.cache` |
| `XDG_DATA_HOME` | The folder for the SDKs of `paron sdk install`, in the place of `~/.local/share` |
