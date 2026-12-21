# Plan

What is next, in the order it makes sense to do it. Each item says what it
unlocks, so the order can be argued with.

## Now

*Nothing in flight.* The pipeline builds, packages and seals an Objective-C app;
see the stage table in the [readme](../README.md).

## Next

### 1. ~~A Swift toolchain that matches the SDK~~ — done, with one rough edge

**Unlocks: most real apps.** Working: with Swift 6.4.2 for Linux (swift.org) and
that toolchain's Swift resources from Xcode (`SWIFT_RESOURCE_DIR`), a Swift app
that imports UIKit compiles, links against Apple's stubs, packages and seals —
`codesign --verify --deep --strict` reports `valid on disk` for the result.

What made it work, and what is left:

* `-resource-dir` must point at Xcode's Swift resources for the version gate to
  pass (the SDK rejects modules whose *build identity* differs, even at the same
  version), and the C compiler's builtin headers must then be added back by hand
  (`-Xcc -isystem <toolchain>/usr/lib/clang/<v>/include`) or every Foundation
  import fails on `stdbool.h`;
* `swiftc` drives the link for Swift targets, so it needs `-sdk`, `-use-ld` and
  `-Xlinker -platform_version` rather than clang's `-isysroot`/`-B`/`-Wl,`.

Still rough: the toolchain has to be put on `PATH` and `SWIFT_RESOURCE_DIR` set
by hand. Finding a matching toolchain automatically (including Swift's build
identity, which the SDK records in its interfaces) would make this invisible.

### 2. ~~A real signature~~ — done

Signing with an Apple Development identity works, verified against `codesign` on
the machine that owns the certificate:

```
Authority=Apple Development: <developer name> (<certificate id>)
Authority=Apple Worldwide Developer Relations Certification Authority
Authority=Apple Root CA
TeamIdentifier=<TEAMID>
Info.plist entries=11
Sealed Resources version=2 rules=10 files=1
```

`xcp` assembles the CMS `SignedData` (openssl cannot emit it), embeds the
certificate chain and any provisioning profile, seals the profile's entitlements,
and records the team identifier in the code directory.

What made it work, in the order it was found:

* only the intermediate that **issued** the leaf belongs in the chain — a keychain
  holds G1…G6 of Apple's WWDR authority and the wrong one fails verification
  without explaining why, so `xcp` now keeps the one whose subject equals the
  leaf's issuer;
* the designated requirement must be the `anchor apple generic` form naming the
  certificate — with `matchExists` 0 and `matchEqual` 1, and the development OID
  stored as content octets rather than DER;
* the two Apple-specific signed attributes (`…100.9.1`, `…100.9.2`) must **not**
  be included: with them a verifier reports the signature as modified.

### 3. ~~Install~~ — done

A bundle built and signed on Linux installs on a device and launches:

```
$ xcrun devicectl device install app --device <udid> HelloIOSObjC.app
App installed: • bundleID: com.example.hello-ios-objc
$ xcrun devicectl device process launch --device <udid> com.example.hello-ios-objc
Launched application with com.example.hello-ios-objc bundle identifier.
```

What each device error along the way meant, since none of them says what is
wrong:

| Device says | Actually |
|---|---|
| `0xe8008029` code signature version unsupported | entitlements are sealed twice (XML in slot -5, **DER in slot -7**); the DER form starts with `APPLICATION 16` and keeps plist key order |
| `0xe8008016` invalid entitlements | a profile grants capabilities the app never asked for; copying its `keychain-access-groups` wildcard poisons the signature |
| `0xe8008018` identity no longer valid | the bundle was signed with the **oldest** certificate in the PKCS#12, which had expired — `xcp` now chooses the newest valid one and its matching key |

### 4. ~~`.xcproj`~~ — done

`xcp` reads the newer JSON format as well as `.pbxproj`, through one model
([ADR 4](adr/0004-pbxproj-only-not-xcproj.md)). A project converted with
`xcp project convert` (and with its `project.pbxproj` removed) builds, packages
and signs exactly as before.

The format was derived from the key names Apple's own tooling embeds — they match
`.pbxproj`'s — and verified by round-tripping this repository's fixtures, which
also exercises "both front ends resolve the same project identically". A project
written by Xcode itself would be a valuable addition to `fixtures/`.

### 5. ~~Target dependencies and schemes~~ — done

* Dependencies build first (`PBXTargetDependency`, with cycles broken rather than
  recursed into), a static-library target is compiled and archived to
  `lib<Name>.a`, and dependents link it. `fixtures/HelloDeps` proves it: a
  library plus an executable that prints what the library returns.
* `-scheme` reads the `.xcscheme` (shared or personal), taking the target from its
  build entries and the configuration from its launch action — so
  `-scheme Everything` builds `HelloDeps` even though no target has that name.

### 6. ~~Real-project settings~~ — done

The three things a project written by someone else does that this tool used to
ignore:

* **`.xcconfig` files** — `baseConfigurationReference` is followed through the
  group tree, `#include` is expanded in place, and `$(inherited)` extends the
  value from further up. The file is the base layer; the configuration's own
  settings still win.
* **`PBXFrameworksBuildPhase`** — frameworks and libraries named by the phase
  become `-framework Name` or a path on the link line, instead of relying on
  `OTHER_LDFLAGS`.
* **`CODE_SIGN_ENTITLEMENTS`** — the app's own entitlements file is what the
  signature carries; the profile's grant only fills in what the app did not ask
  for. With no `--profile`, one that grants the bundle identifier is found
  automatically, preferring the one that lasts longest.

Plus **incremental builds** (an object is reused when its source and its recorded
command are unchanged) and **`xcp doctor`**. `fixtures/HelloRealistic` exercises
all of it: an xcconfig chain, a frameworks phase, and an entitlements file.

### 7. ~~Simulator support~~ — done

`-sdk iphonesimulator` builds for the simulator: the SDK is found through
`$IPHONESIMULATOR_SDK` or Xcode, the triple carries `-simulator`, and the link
uses `-platform_version ios-simulator`. The bundle records the platform keys a
launcher checks (`CFBundleSupportedPlatforms`, `MinimumOSVersion`,
`UIDeviceFamily`).

Two things had to be right before the simulator would run it, and neither error
said so:

* an ad-hoc signature must have **no team** — a `teamOffset` pointing at an empty
  string reads as "this code has a team, and its signature does not validate";
* the bundle's `Info.plist` needs the platform keys, or the app installs and the
  launcher refuses to start it.

`xcrun simctl install booted` + `simctl launch booted` then show the app running.

### 8. ~~Copy-files and shell script phases~~ — done

* **`PBXCopyFilesBuildPhase`** puts frameworks and plug-ins where the loader looks
  (`Frameworks/`, `PlugIns/`, or a `dstPath`), and they are sealed into the
  signature with everything else.
* **`PBXShellScriptBuildPhase`** runs in phase order: scripts before the sources
  phase generate code, scripts after it work on the bundle and run once it exists
  — before signing, so their output is sealed. They get `ACTION`,
  `CONFIGURATION`, `TARGET_NAME`, `SRCROOT`, `PROJECT_DIR`, `BUILT_PRODUCTS_DIR`
  and `PLATFORM_NAME`, with absolute paths (a relative one resolves against the
  project and writes the output somewhere else). `XCP_SKIP_SCRIPTS=1` skips them.

A simulator build carries **no entitlements**: it is signed ad-hoc, and a
restricted entitlement without a profile behind it is exactly what the simulator
refuses to launch.

### 9. ~~Test bundles~~ — done

`xcp test --project … --target …` builds a unit-test target as a `.xctest`
bundle and runs it with the platform's `xctest` agent in the simulator, reporting
the summary and exiting non-zero when anything fails.

What a test bundle needed, beyond an application:

* the product type `com.apple.product-type.bundle.unit-test` produces
  `<Name>.xctest` with `CFBundlePackageType = BNDL`;
* it links with `-bundle -undefined dynamic_lookup` — no entry point, and the
  host's symbols are resolved at load time;
* `FRAMEWORK_SEARCH_PATHS` has to reach the *compiler* as `-F` (XCTest's headers
  live in the platform's developer frameworks, not in the SDK), and
  `$(DEVELOPER_DIR)` has to be a setting, since projects reference it;
* on macOS the compiler's own linker is used rather than `ld64.lld`, which is
  what a Linux host needs.

## Later

* **Resource compilation, now a real goal** — `actool` and `ibtool` are to be
  built here, so nothing but the SDK depends on a Mac. Started: `Assets.car` is
  decoded (`docs/CAR.md`) and `xcp::car` reads a catalogue `actool` produced —
  header, block table, variable tree and chunks — against a real fixture. Next is
  the rendition descriptor (`RATC`) so the writer can emit one, then `ibtool`'s
  `.storyboardc`. Until then the workflows below still apply: the compiled
  artefacts are static files, so a Mac compiles them once and `xcp` ships them
  (see the readme's "Assets and storyboards"). Investigated for completeness: an
  asset catalog compiles to a `BOMStore` (Apple's binary archive format) carrying
  `RATC` rendition tables, and a storyboard to a keyed-archive `.nib` inside a
  `.storyboardc` directory. Both are versioned binary formats with no
  specification; reimplementing them is a project of its own, and guessing a
  format is exactly what this repository avoids.

  Meanwhile the build **refuses** to ship them rather than silently producing a
  bundle that loses images or crashes on a launch storyboard, with
  `XCP_COPY_UNCOMPILED_RESOURCES=1` as the explicit opt-out and `xcp resources`
  to list what a target carries.
* **Test bundles** — build `XCTest` bundles and run them, which needs the install
  path for a test host.


* **Synthesise the scene manifest** when a project's `Info.plist` has none: iOS 26
  terminates such an app at launch, and a build tool is the right place to notice
  and say so (or to add the entry, as Xcode's template does).

* **Target dependencies** — build several targets in dependency order, and link
  static libraries and frameworks produced by the same project.
* **Schemes** — read `.xcscheme` files for actions, configurations and test
  targets, rather than mapping `-scheme` onto a target name.
* **Test targets** — build test bundles (`XCTest`), which needs 2 and 3 to run.
* **Device families, watchOS and tvOS** — the platform abstraction is written to
  allow it; nothing else is.
* **Signing identities on Linux** — importing a `.p12` and signing locally,
  without a Mac in the loop.
