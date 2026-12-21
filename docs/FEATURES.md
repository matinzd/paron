# What works

What does not is in [`LIMITATIONS.md`](LIMITATIONS.md).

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
