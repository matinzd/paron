# Plan

What is left to do, then what is done and what each step taught.

The pipeline builds, packages, signs and archives Objective-C and Swift apps; see
the stage table in [`FEATURES.md`](FEATURES.md).

## Order

1. **Fix what breaks real apps.** Build open source apps on Linux and fix what stops them.
   [Swift Build](SWIFT_BUILD.md) is the engine now, which also does most of step 2.
2. **CocoaPods.** Many older apps and React Native apps need it.
3. **Storyboards.** Most of the time goes here. The old layout guides, collection views,
   size classes, bars, gesture recognizers, effect, web and map views, every kind of control,
   nearly every kind of controller, and objects beside a view or a controller work. Next are the
   other elements, in the order of how many documents of open source apps each one stops.
4. **Asset catalogues.** Icons in layers and the other kinds of set.
5. **App Intents.** The rest of the description that the system reads.
6. **Ready to release.** A release to download, and the checks below.

Later, after the storyboards:

* a GitHub Action that builds an app on Linux ([issue 184](https://github.com/matinzd/paron/issues/184));
* certificates and profiles with an App Store Connect API key
  ([issue 185](https://github.com/matinzd/paron/issues/185));
* one command that installs and starts an app on an iPhone
  ([issue 186](https://github.com/matinzd/paron/issues/186));
* a command that takes the arguments of `ibtool`, and Windows;
* more checks that run by themselves: a build of the open source test apps each night
  ([issue 190](https://github.com/matinzd/paron/issues/190)), a warning when a build gets much slower
  ([issue 191](https://github.com/matinzd/paron/issues/191)), the comparison on the beta versions of
  Apple ([issue 192](https://github.com/matinzd/paron/issues/192)) and tests with damaged storyboards
  and images ([issue 193](https://github.com/matinzd/paron/issues/193)). The first one is the most
  useful.

### Ready for production

`paron` is ready for production when all of this is true:

* **Real apps build.** Of a fixed list of 30 different open source projects that Xcode builds, at
  least 27 build on Linux without a change to the project, start in the simulator and show the same
  first screen as Xcode's build. The list has at least five apps with CocoaPods, a React Native
  app, an app with a widget and an app with Core Data. On 2 January 2027, 36 apps that `paron`
  built on a Mac had the same first screen as Xcode's build
  ([result](SWIFT_BUILD.md#all-apps-on-the-macs-of-github)). For builds on Linux, this is checked
  only for three small apps, so the condition is not met yet.
* **A real iPhone runs them.** Three of these apps, built and signed on Linux, run on an iPhone
  with the right icon and images. Three example apps do since 29 December 2026.
* **The App Store takes them.** An upload that was built on Linux is processed, and installs
  through TestFlight. An example app did on 29 December 2026.
* **Nothing is lost without a message.** [`COVERAGE.md`](COVERAGE.md) has 0 under **Lost**, and no
  open bug gives a wrong app without a warning.
* **Others can use it.** There is a licence, a release to download and a guide to install it, and
  CI passes.

The estimate of 26 December 2026 is between 6 January and 19 February 2027, for the 43 to 74 pull
requests that are left. Since 23 December, about 6 pull requests of this plan reached `master` each
day. The estimate takes 6 a day for the early date and 2 a day for the late one, and adds 3 to 14
days for the last checks. Reviews, storyboards and formats that are not known yet decide the date
more than the rest.

## Next

* **Files in another case that a setting leaves out.** `paron` gives Swift Build the path as the disk
  has it. A pattern in `EXCLUDED_SOURCE_FILE_NAMES` with the case of the project then does not find
  the file, so the build has a file that Xcode leaves out.
* **A folder with an accent that a Swift package copies.** Xcode gives it a name with accents of their
  own, and an app from Linux has the name of the disk ([more](SWIFT_BUILD.md#names-with-accents)).
* **`-exportArchive`.** `--ipa` writes an `.ipa` with the signature of the archive. Xcode can sign an
  archive again for the App Store or for testers, as an options file says.
* **CocoaPods.** `-workspace` builds, with the scripts of CocoaPods, and all pods of one app built in
  a trial ([`SWIFT_BUILD.md`](SWIFT_BUILD.md#an-app-with-cocoapods)). That app has to be started again.
* **Expo without steps by hand.** New apps of React Native and Expo build, and so do some real ones.
  Three parts of Expo work only on a Mac, and have to be changed first
  ([`SWIFT_BUILD.md`](SWIFT_BUILD.md#expo)). A better place for that is Expo itself.
* **`xcodebuild` in a script of an app, on a Mac.** With the engine of `paron` on a Mac, such a build
  does not work when it has Swift packages. On Linux it does.
* **`import CoreNFC` in an app extension.** The build stops
  ([why](LIMITATIONS.md#projects-and-toolchain)). It can work when Swift Build compiles the modules of the SDK without
  `-application-extension`, which is one more change to it.
* **Binary data models of old apps.** A `.xcdatamodel` can have a file `elements` in place of
  `contents`. The build stops, and only says that it does not find a file.
* **An app icon that is not there.** When `ASSETCATALOG_COMPILER_APPICON_NAME` names an icon that
  no catalogue has, `actool` stops with an error. `paron` takes the first one, with a warning.
* **PDF and SVG images like the ones of `actool` in every case.** Text in a PDF
  without its font, print colours, blurs, masks and lines without a width
  ([issue 179](https://github.com/matinzd/paron/issues/179)).
* **The rest of asset catalogues.** Image sets, sprite atlases, data sets, symbol sets, colour sets, sticker
  packs and the app icon compile ([`CAR.md`](CAR.md)). Left out with a warning: slicing, images for a size class or a display gamut, and the 16-bit picture for colours outside sRGB ([issue 341](https://github.com/matinzd/paron/issues/341)). The
  pixel predictor of `dmp2` would make the file smaller.
* **An app that has only an extension for Messages.** A sticker pack in an app that can start builds.
  An app without code of its own, `com.apple.product-type.application.messages`, stops the build. It
  needs another program of Xcode and its own kind of icon.
* **The layered icon of an Icon Composer file.** `paron` compiles a flat picture of it.
  `actool` also writes the layers, gradients, shadow and translucency, from which iOS 26 draws the
  glass effect, and a dark and a tinted picture. How `Assets.car` stores the layers is not decoded.
* **Test an App Store upload with an icon of many sizes.** An upload can get stuck in processing
  when another tool than `actool` wrote the catalogue. Two other projects saw that with an icon of many
  sizes, and not with a single 1024×1024 one. With `paron`, a single one works
  ([more](ARCHIVE.md#upload-to-app-store-connect)).
* **Sanitizers, code coverage and link-time optimization on Linux.** They give a warning
  ([`LIMITATIONS.md`](LIMITATIONS.md#build-settings)). The first two need a library of the compiler
  in the app, and the last one a linker that reads the files of clang.
* **`-showBuildSettings` as Xcode shows it.** Swift Build knows all the values, but its command has
  no way to print them.
* **Our changes to Swift Build.** One is
  [offered to it](https://github.com/swiftlang/swift-build/pull/2124). The others can follow.
* **The rest of the description of App Intents** ([more](SWIFT_BUILD.md#app-intents)): the content
  types of `Transferable`. The model for phrases that are nearly the same, which
  `appintentsnltrainingprocessor` makes, comes after them.
* **The rest of Interface Builder.** Simple storyboards and xibs compile, with
  outlets, actions, constraints, segues and controllers. Some views and settings are refused
  ([`LIMITATIONS.md`](LIMITATIONS.md#storyboards-and-xibs)). [`COVERAGE.md`](COVERAGE.md)
  counts what is left.
* **The rest of Apple's macros on Linux.** The ones of FoundationModels and TipKit stop the
  build ([`SWIFT.md`](SWIFT.md#the-macros)).
* **Build a Swift app against Apple's SDK in CI, on Linux.** The licence does not let the repository
  have the SDK, so the tests on Linux use small modules in its place. On a Mac, GitHub builds the
  example apps with the engine and the tools of Linux, and
  [compares them with Xcode's](SWIFT_BUILD.md#the-comparison-with-xcode). A build in the container is
  still done by hand. Of the apps of others, only four small ones are built on Linux since 2026-12-31
  ([more](SWIFT_BUILD.md#the-apps-of-real-apps)).
* **What the comparison with Xcode found.** The entitlements of a simulator build
  ([issue 196](https://github.com/matinzd/paron/issues/196)) and three entries of an asset catalogue
  ([issue 197](https://github.com/matinzd/paron/issues/197)) are not the same as Xcode's. The apps look
  and work the same without them.
* **More in `paron check`.** It does not know the macros that are missing and the traits of Swift
  packages. Both stop a build.
* **Find a matching Swift toolchain automatically.** Today its `swiftc` has to be on
  `PATH`.
* **Metal and Core ML compilers.** Such files stop the build today, with
  the compiler they need named.
* **The names of some languages in a string catalogue.** `xcstringstool` writes the short name of a
  language, such as `ku-TR` for `kmr-TR` and `sr-RS` for `sr-Cyrl-RS`. `paron` keeps the name of the
  catalogue.
* **Intent definitions in Objective-C.** The classes are written in Swift only. An app in Objective-C
  needs the same ones as a header and an implementation.
* **Conditions and expressions in Core Data models.** They are texts such as `name BEGINSWITH "A"`,
  and Core Data wants them as objects. Fetch request templates, fetched properties, derived attributes
  and the conditions of indexes need a parser for them. Composite attributes are missing too.
* **Windows.** Parked for later. First test `paron` in WSL and write a guide, then look at Windows
  itself. Nothing of this is tested yet.
* **Device families, watchOS and tvOS** — the platform abstraction is written to
  allow it; nothing else is.

## Done

### 1. A Swift toolchain that matches the SDK

With Swift 6.4.2, Apple's build or the open-source one, a Swift app that imports
UIKit compiles, links against Apple's stubs, packages and seals —
`codesign --verify --deep --strict` reports `valid on disk` for the result.

What it took:

* the compiler's version must match the SDK's; its build tag does not have to. `paron`
  compares major and minor (`6.4`) and refuses a mismatch before compiling;
* `-sdk` is enough for a matching compiler to find the SDK's modules and its own
  `SwiftShims`;
* `swiftc` drives the link for Swift targets, so it needs `-sdk`, `-use-ld` and
  `-Xlinker -platform_version` rather than clang's `-isysroot`/`-B`/`-Wl,`.

On Linux the toolchain also misses headers, macros and a function of the compiler;
[`SWIFT.md`](SWIFT.md) says what `paron` adds. A UIKit app and a SwiftUI app that were built in the
container run in the iOS 27.2 simulator.

### 2. A real signature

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

`paron` assembles the CMS `SignedData` (openssl cannot emit it), embeds the
certificate chain and any provisioning profile, seals the profile's entitlements,
and records the team identifier in the code directory.

What made it work, in the order it was found:

* only the intermediate that **issued** the leaf belongs in the chain — a keychain
  holds G1…G6 of Apple's WWDR authority and the wrong one fails verification
  without explaining why, so `paron` follows the issuer names up from the leaf and
  keeps only those certificates;
* the designated requirement must be the `anchor apple generic` form naming the
  certificate — with `matchExists` 0 and `matchEqual` 1, and the development OID
  stored as content octets rather than DER;
* the two Apple-specific signed attributes (`…100.9.1`, `…100.9.2`) must **not**
  be included: with them a verifier reports the signature as modified.

### 3. Install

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
| `0xe8008018` identity no longer valid | the bundle was signed with the **oldest** certificate in the PKCS#12, which had expired — `paron` now chooses the newest valid one and its matching key |

### 4. `.xcproj`

`paron` reads the projects that Xcode 27.2 writes in the newer format, through one model
([ADR 4](adr/0004-read-both-project-formats.md)). `xcodebuild -convert-project xcproj` converted our
example projects, and `xcodebuild -dumpPIF` says what Xcode reads in them: the tests compare that
with the description of `paron` ([`NewFormat`](../fixtures/SwiftBuild/NewFormat)).

Postponed: writing the format. `paron project convert` wrote a file that Xcode could not open, so the
command is gone. On a Mac, Xcode converts a project in both directions.

### 5. Swift Build

`paron` had an engine of its own, which chose the order of the work and the arguments of the
compilers. [Swift Build](SWIFT_BUILD.md), the engine inside Xcode, took its place on Linux, and on a
Mac `paron` calls Xcode ([decision](adr/0010-build-with-swift-build.md)). Swift Build builds more
[apps of other people](SWIFT_BUILD.md#apps-of-other-people) than the old engine.

What it took: a description of the project that is the one of Xcode, a stand-in for each tool that
only a Mac has, and five small changes to Swift Build.

### 6. Real-project settings

* **`.xcconfig` files.** `baseConfigurationReference` is followed through the group tree, `#include`
  is expanded in place, and `$(inherited)` extends the value from further up. As in Xcode, the file
  to include is next to the one that names it, or else next to a file that led there (the nearest
  first), or else in the folder of the project. `paron` reads them for
  `-showBuildSettings` and to choose the platform; for a build, Swift Build reads them itself.
* **`CODE_SIGN_ENTITLEMENTS`.** The app's own entitlements file is what the signature carries.
  With no `--profile`, one that grants the bundle identifier is found automatically, preferring
  the one that lasts longest.
* **`paron doctor`** says what this machine still needs.

### 7. Simulator support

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

### 8. Entitlements in the simulator

A signature for the simulator has no entitlements: it is ad-hoc, and a restricted entitlement without
a profile behind it is what the simulator refuses to launch. They are in a section of the program, as
with Xcode.

### 9. Test bundles

`paron test --project … --target …` builds a unit-test target as a `.xctest`
bundle and runs it with the platform's `xctest` agent in the simulator, reporting
the summary and exiting non-zero when anything fails.
