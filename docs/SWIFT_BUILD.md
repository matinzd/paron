# Swift Build as the engine

[Swift Build](https://github.com/swiftlang/swift-build) is the engine inside Xcode, and Apple has
its source open. On Linux, `paron` builds iOS apps with it, without an option:

```sh
paron xcodebuild build -project App.xcodeproj -scheme App \
    -destination 'generic/platform=iOS Simulator'
```

It needs Swift Build beside `paron` ([how to get it](#get-swift-build)). Without it, a build stops and
says so. It builds only for iOS.

On a Mac, `paron` calls the `xcodebuild` of Xcode, which has Swift Build in it
([more](BUILD.md#on-a-mac)). With a Swift Build that you compiled there, and its folder in
`PARON_SWIFT_BUILD`, a Mac builds as Linux does.

The app is in `.build/Build/Products/Debug-iphonesimulator`, beside the project: inside the folder of
`-derivedDataPath`, the names are the ones of Xcode. The output, the warnings and the errors look
like the ones of `xcodebuild` too. Without `-sdk` and `-destination`, the project chooses the
platform, and not this computer.

## The result

It works. With [five small changes](#our-changes), Swift Build `swift-6.4.4-RELEASE` builds these
apps for the simulator, with `paron` in the place of the tools of Xcode:

| App | What it tries | In the simulator |
| --- | --- | --- |
| `HelloStoryboard` | A storyboard with an outlet, an image and an icon. Also built for a device | Runs |
| `HelloSwiftUI` | SwiftUI and macros | Runs |
| `HelloAssets` | Objective-C, a catalogue and translations | Runs |
| `HelloCoreData` | A Core Data model with two versions, and a store that moves from one to the other by a mapping model | Runs |
| `HelloCxx` | Swift that calls C++, with its text and a container, and C++ that calls Swift. Both also call a C++ library that Xcode compiled. A library for distribution can have types of C++ in its interface. On Linux, `paron` does not see a `-cxx-interoperability-mode` that is only in a configuration file (`.xcconfig`), and such a library stops the build | Runs |
| `HelloResources` | The names of images, colours and texts in Swift, plurals, and an app icon of one large picture | Runs |
| `HelloRealistic` | Configuration files, a static library | Runs |
| `SwiftBuild/TwoProjects` | A workspace: an app, and a framework from another project | Runs |
| `HelloFrameworks` | Five targets, one of them a static framework | Runs |
| `HelloPods` | A pod with resources, as a framework in one app and as a static library in another | Both run |
| `SwiftBuild/Packages` | Three Swift packages, with C code, resources and a dynamic library | Runs |
| `SwiftBuild/Macros` | A Swift package with a macro, which the app and the package use | Runs |
| `SwiftBuild/Binaries` | A Swift package with four XCFrameworks: a dynamic framework, a static library in C, one in Swift, and a zip. Also built for a device | Runs |
| `HelloIntents` | App Intents with parameters, an enum, an entity with its query, properties with a getter, a `@UnionValue`, types with Apple's schemas, a file, a day, a duration and a length as values, summaries, App Shortcuts with German phrases, a framework and a package with intents, and a widget with settings | Runs, Shortcuts runs its intents, Shortcuts and Spotlight show its App Shortcuts, and the widget has its settings |
| `HelloIntentDefinition` | An intent definition with a type, an enum, reasons, and German texts. The app calls the classes that are made of it | Runs |
| `HelloStickers` | A sticker pack for Messages: two pictures and one that moves, with the icon of the pack. Also built for a device | Runs, and reads the pack in its extension |
| `HelloExtension` | A share extension, and entitlements that name the team | Runs, with its keychain group |
| `HelloExtensionKit` | An app with its own extension point, and an extension for it (ExtensionKit) | Runs, and finds its extension |
| `HelloTests` | A test bundle | Its tests run |

The apps have the same files as the ones of Xcode, and the same `Info.plist` except
the version of the Mac, which Linux does not have. There is one difference: Xcode
builds a workspace with two more libraries, for its previews. The nibs of `HelloStoryboard` have the same objects and
values. GitHub [compares them](#the-comparison-with-xcode) for each change of the code.

## Signatures and archives

The build signs each part when Xcode does, so an extension or a framework has its own signature and
its own entitlements. [`DEVICE.md`](DEVICE.md) describes `--identity`, `--profile` and `--team`. Without an identity, the signature names nobody, and a device
does not start the app.

* **Entitlements.** They are the ones that Xcode writes: `$(AppIdentifierPrefix)` is the team of
  `--team`, or else of the certificate. The profile gives an app its identity. An entitlement that the
  profile does not have gives a warning, because a device refuses such an app. The ones that
  are only for a Mac, such as `com.apple.security.app-sandbox`, are left out, as in Xcode. An app for
  the simulator has its entitlements in a section of the program.
* **The password** of the identity is in a file that only you can read, and that goes away after the
  build. Swift Build writes its commands and their variables into its folder, so it does not get
  the password.
* **Archives.** `archive` makes the same `.xcarchive` as Xcode, with a `.dSYM` for each program, and
  without the symbols in the app. `--ipa` writes the `.ipa` too.

`codesign --verify --strict` of Apple accepts the apps for the simulator, and the signatures of the
ones for a device. No device started such an app yet: the test identity is not from Apple.

## Tests

`paron test` builds a test bundle, also with Swift Testing. On a Mac it runs the
tests in the simulator. Linux has no simulator, so there the command says where the bundle is, and
its exit code is 1.

The libraries for tests are not in the SDK but beside it. To build tests on Linux, copy these two
folders of `iPhoneSimulator.platform/Developer` with the SDK, and keep their places: `Library`
(`Frameworks` and `PrivateFrameworks` are enough) and `usr/lib`. The SDK is in `SDKs` beside them.

## Workspaces and CocoaPods

This is where Swift Build helps most.

* **Workspaces.** `-workspace App.xcworkspace -scheme App` builds the targets of the scheme, also
  from more than one project. A product of one project goes into another without more work. The
  messages for a wrong workspace or scheme, and the exit codes, are the ones of Xcode.
* **Schemes.** `-list` shows the schemes that Xcode shows, with the ones that Xcode makes for a
  target without a scheme file. A build takes the targets that Xcode takes, also an app that only the
  launch or profile part of a scheme names. The schemes of the packages of an app, and of the projects that a project
  refers to, are not in the list.
* **A package without a project.** `paron xcodebuild -scheme Kit` in the folder of a `Package.swift`
  builds the package, as the scripts of Expo do. The schemes are the ones that Xcode makes: one for
  each library and program and `<package>-Package` for all, or only one with the name of the package
  when it has one product. Not supported are the tests, a scheme that is a file in `.swiftpm`, and a
  package that has no library and no program. Each of these stops with an error. A program that is
  only a target and no product is left out, with a warning. In a build for a device, `paron` signs a dynamic library also when Xcode leaves it without a signature.
* **Dependencies that no project names.** An app of CocoaPods links `Pods_App.framework` and does
  not say which target makes it. Swift Build finds the target by its product, when it is asked for
  implicit dependencies. A copy of `TwoProjects` without the named dependency, and with a script
  that copies the framework into the app as the one of CocoaPods does, builds. Without implicit
  dependencies the same app fails.
* **Scripts.** Swift Build is the same code that runs them in Xcode, with the same variables. On a
  Mac, `/bin/sh` is `bash`, and on Ubuntu it is `dash`: `paron` runs a script of a project that
  names `/bin/sh` with `bash`, as on a Mac. The `bash` of Linux is newer, and two forms that work on
  a Mac stop a script there: `source lib.sh` for a file in the current folder (write
  `source ./lib.sh`), and, after `set -e`, `((k++))` when `k` is 0 (write `k=$((k+1))`).

  A script can call the tools of `paron` by their names, also with `xcrun`, and by the path that they
  have on a Mac, such as `/usr/bin/codesign`. Linux does not have these paths, and `paron` does not
  write into `/usr/bin`. It gives each `bash` of a build a file with functions that have such names
  ([`mac-paths.sh`](../crates/paron/src/swift_build/mac-paths.sh), in the variable `BASH_ENV`). Two more
  are in it: `/bin/sh`, and `/bin/cp`, which takes the options `-X` and `-c` of a Mac. The functions
  work only when `bash` itself starts the call: not after `exec`, `command`, `env`, `xargs` or
  `find -exec`, not for a check such as `[ -x /usr/bin/xcrun ]`, and not in a script whose own first
  line names another shell than `bash`.

  `bash` has such functions only without `--posix`. So a script for `/bin/sh` that has one of these
  paths in it runs without. `paron` looks in the text of the script phase, or of the file or the text
  after `-c` that `/bin/sh` starts. It does not find a path in a file that the script reads
  (`. ./sign.sh`), in the input of `/bin/sh`, or in a file after an option with a value
  (`/bin/sh -o pipefail file`). In a script without `--posix`, these forms are not as on a Mac:
  * `echo x > $OUT` stops when the path in `OUT` has a space. Write `"$OUT"`.
  * After `. file`, `exec < file` or `: > file` with an error, the script goes on.
  * `echo` takes `-n`, `-e` and `-E` as options, and a Mac prints them.
  * In `VAR=x export OTHER`, and the same with `:` or `eval`, `VAR` is lost after the command.

  The script of a build rule still has the `/bin/sh` of Linux. A script that calls a program that
  `paron` does not have, such as `/usr/bin/sips`, stops the build.

### The scripts of CocoaPods

`HelloPods` is an app with a pod, once as a framework (`use_frameworks!`) and once as a static
library. Its scripts are the ones that `pod install` 1.17.0 wrote:

| Script | What it needs on Linux |
| --- | --- |
| Check Pods Manifest.lock | Nothing more |
| Embed Pods Frameworks | `bash`, `file`, `rev`, `rsync`, and `/usr/bin/codesign` |
| Copy Pods Resources | `bash`, `rsync`, and `xcrun` for `ibtool` and `actool` |
| Copy generated compatibility header, of a static pod in Swift | `ditto` |

* **The shell.** The script of the project starts one in `Target Support Files`, which names
  `/bin/sh` too. `paron` also runs that one with `bash`.
* **`/usr/bin/codesign`.** Linux does not have it, and `paron` does not write into `/usr/bin`. It gives
  `bash` a function with that name, which calls the `codesign` of `paron`. The files of the pods stay
  as they are.
* **The other programs.** On Ubuntu, `apt install bsdextrautils file rsync` has them. Without one of
  them, the build stops before it starts and names it.

Both apps show the same screen as the ones of Xcode, and Apple's `codesign --verify --deep --strict`
accepts them. In an app for a device, the pod has the signature of the certificate too.

### React Native

A new app of React Native 0.89 builds on Linux. Three things are different from a Mac:

* **The tools for `pod install`.** The scripts of React Native call `xcodebuild` and `xcrun`. Put the
  tools of `paron` at the end of the `PATH`, so that the ones of Linux with the same name, such as
  `strip`, stay the first:

  ```sh
  paron tools ~/.local/share/paron/tools
  export PATH="$PATH:$HOME/.local/share/paron/tools/Paron.xctoolchain/usr/bin"
  pod install
  ```

* **The Hermes compiler.** The app calls the one for a Mac, unless a setting names another. The
  package has one for Linux too. It is for an Intel processor, so a computer with an ARM processor
  needs an emulator for it, such as QEMU or Rosetta:

  ```sh
  hermesc="$PWD/../node_modules/hermes-compiler/hermesc/linux64-bin/hermesc"
  paron xcodebuild -workspace App.xcworkspace -scheme App -configuration Release \
    -destination 'generic/platform=iOS Simulator' HERMES_CLI_PATH="$hermesc"
  ```

* **React Native that is compiled from its source, on a computer with an ARM processor.** The
  `configure` of glog is from before such computers and stops with "cannot guess build type". Set
  `build_alias=aarch64-unknown-linux-gnu` for `pod install`.

### Expo

Apps of Expo 57 and 58 build on Linux too, with the steps for React Native. Some parts of Expo work
only on a Mac, so change them after each `npm install`, and before `pod install`:

```sh
cd node_modules
sed -i -E "s#(xcrun --sdk macosx )?clang -x c#clang -target arm64-apple-ios16.4 -nostdlib --ld-path=$HOME/.local/share/paron/tools/Paron.xctoolchain/usr/bin/ld -x c#" \
  expo-modules-jsi/apple/scripts/create-stub-xcframework.sh
cp @expo/modules-macros-linux-*/ExpoModulesMacros expo-modules-macros/apple/ExpoModulesMacros
sed -i "s/process.platform !== 'darwin'/false/" expo-modules-autolinking/build/platforms/apple/apple.js
```

* The first one compiles an empty library, which only `pod install` looks at. It is for a Mac,
  and `paron` has no SDK for one.
* The second one is the program of Expo's macros. Expo has it for Linux too, but its pods name the
  one for a Mac. Before `expo-modules-macros` 0.21.0 it is only for a Mac, so leave this line out
  with Expo 57, and with an `expo-modules-core` before 58.0.23.
* The third one is for Expo 58, and changes nothing in Expo 57. It looks for the classes of the
  modules. Without it the build stops, with "Scanning for @ExpoModule classes didn't complete".

Expo 57 has the program of its macros only for a Mac, but its sources are there too. An app needs it
only when one of its modules uses such a macro. Then the build stops with "compiler plugin
'…/ExpoModulesMacros-tool' could not be loaded: Exec format error". Make the program for Linux in the
same folder `node_modules`, which takes a few minutes:

```sh
cd @expo/expo-modules-macros-plugin/apple
swift build -c release
cp .build/release/ExpoModulesMacros ExpoModulesMacros-tool
```

### Programs for a Mac

Some pods bring a program for a Mac, and a script of the app calls it. Linux cannot run it, and its
own error can be hard to read: a shell can even take the program for a script. `paron` names the
program, the script and the target:

* **Before the build,** in a warning, for each program that a script names and that is there already.
  `paron` finds it by the settings, such as `${PODS_ROOT}`, also in a shell script that the script
  calls. It says nothing about a script that uses `uname` or `OSTYPE`, because that one knows Linux.
* **After a script failed,** in an error, by the output of the script. This also finds a program that
  the script downloads. The error names the programs of the other scripts too.

Nothing is skipped, because a script can make code that the app needs. A script that goes on after
the error works as before. There are two ways to repair one that does not:

* Install the Linux version of the program, and let the script call it.
* If the build does not need the result, let the script stop first on Linux:
  `[ "$(uname)" = Darwin ] || exit 0`

A program that a script finds only by a variable of its own has no warning before the build. One that
fails without an error in the output has no name.

### Pods without their files

`pod install` on Linux can leave the folder of a pod empty, without an error. It happens when the
archive of the pod has hidden files of a Mac (`._Name`) beside its folder: CocoaPods then looks for the
files one folder too high, finds none and removes the rest. The copy in its cache is empty too, so the
next `pod install` does not help. The build would only stop later, at a module that it cannot find.

`paron` looks at the folders of the pods that the app uses before the build:

* **The podspec names files for iOS:** the build stops, with the names of all such pods and the
  commands that download them again.
* **The podspec names none:** nothing happens. Such a pod only brings other pods, and an empty folder is
  right.
* **There is no podspec to look at:** a warning, which comes again when the build fails.

The podspec is in `Pods/Local Podspecs` or in the cache of CocoaPods, for the version in
`Pods/Manifest.lock`. `paron` finds the cache in its usual place, or by `CP_CACHE_DIR` and `CP_HOME_DIR`.
It is not there when `pod install` ran on another computer or as another user. A pod with a `:path` is
not checked.

### An app with CocoaPods

[SwiftHub](https://github.com/khoren93/SwiftHub) (commit `5f44f53`) is an open source app
with 60 pods, which have 91 targets. It was tried three times. The first time, `pod install` ran on a Mac.
After that, everything ran on Linux.

* **The description is right.** `paron pif` describes the 94 targets as Xcode does. The only
  differences are the type of the privacy files and a path for the results of tests.
* **All the pods build**, and so does the app, with the Swift names of its 123 texts and its images.
* **The scripts of CocoaPods run**, without a change to the system. The first two times, the build
  stopped at `/usr/bin/codesign`. With the `codesign` of `paron tools` at that place, Apple's
  `codesign --verify --deep --strict` accepted the app. [`paron` does this itself
  now](#the-scripts-of-cocoapods), and the app of the third build has its 48 frameworks, each with a
  signature. The script that copies the XCFrameworks of three pods runs too.
* **The app started, and then stopped at its first icon.** Its icons are PDF files, which `paron`
  could not draw then. With only `Assets.car` from the build of Xcode, the app ran and its first screen
  looked the same. `paron` draws the 68 icons now, and a test app in the simulator finds each one by
  its name. The app of the third build was not started.

Apart from the PDF files, one image of a pod and two libraries that Xcode adds for its previews, the
app had the same files as the one of Xcode. The third build took 4 min 20 s with 4 processors.

`pod install` works on Linux with two variables. The container of Swift sets `SWIFT_VERSION` to
`swift-6.4.4-RELEASE`, which CocoaPods cannot read, so it must be unset. The archives of three pods of
Google have hidden files of a Mac, and CocoaPods then [leaves the folder of the pod
empty](#pods-without-their-files). `TAR_OPTIONS="--exclude=._*"` prevents that.

SwiftLint and the code generator of Apollo are [programs for a Mac](#programs-for-a-mac) in their pods,
and the build stops at their scripts. For this test they were replaced by empty scripts: the generated
code is in the repository, and SwiftLint makes none.

## The scripts of a scheme

A scheme can have scripts before and after its build and its archive. `paron xcodebuild` with `build`
or `archive` and `-scheme` runs them as Xcode does:

* All scripts before the build run, and if one of them fails, the build does not start. The scripts
  after it run if the build is good. If the build fails, they run only if the scheme has
  `runPostActionsOnFailure`. Only with this attribute, they get `IDE_BUILD_OPERATION_RESULT`, which is
  `Succeeded` or `Failed`.
* A script gets the settings of the target that the scheme names for it, as `-showBuildSettings` shows
  them, so fewer than with Xcode. In an archive, they have the folders of the archive. They are read
  one time, before the first script. `SCHEME_NAME`, `SCHEME_ACTION_NAME` and `WORKSPACE_PATH` are
  there too.
* An archive has the scripts of the build too. If one of them fails, there is no archive. The scripts
  before the archive run after the build, and can change the app. Those after it get `ARCHIVE_PATH`,
  `ARCHIVE_PRODUCTS_PATH` and `ARCHIVE_DSYMS_PATH`. If one of the archive fails, the archive is still
  good, and `paron` shows a warning. If the archive cannot be written, the ones after it still run,
  without these three values, and the exit code is 70.
* A script can write a file that the build needs. `paron check` runs no script, and says so.

These do not run, with a warning:

* Those of the build in a `clean`. Xcode runs them there too.
* All of them when the command has `-target` too. Xcode refuses such a command.
* A script with the settings of a target that is not an entry of the scheme, or that is in another
  project than the first entry.
* A script with the settings of a target for another system. Its `SDKROOT` is for that system, such as
  `macosx`, whatever the command says. Or its `SDKROOT` and `SUPPORTED_PLATFORMS` do not name iOS, and
  there is no `-sdk` or `SDKROOT=` in the command. Xcode runs such a script with the settings of the
  other system, or with those of iOS if there is one of these two options.
* A script for a shell that is not on this computer, such as `/bin/zsh` on some Linux systems, or for
  a shell with arguments. Also an email.

## Swift packages

`swift package dump-pif` of the package manager describes packages for Swift Build. For
`SwiftBuild/Packages` it writes the same targets, files and settings as Xcode, except a few that
only the package manager has and the oldest tvOS. So `paron` only writes a package that depends on
the ones of the project, and lets the package manager do the rest: get the packages, choose the
versions and describe them. It takes the versions from the `Package.resolved` of the project. As in
Xcode, only the packages that the project lists count, and not an old entry that it still has. A
target finds a product by its name, also when its entry names another package.

Two apps from other people run in the simulator: HotProspects of
[HackingWithSwift](https://github.com/twostraws/HackingWithSwift), which gets a package with
resources, and [Blear](https://github.com/sindresorhus/Blear), with an extension.

### Macros

A `macro` target of a package is a program for the computer that builds. So `paron` gives it none of
the settings that only fit the phone, such as the architecture, the signature and the options of the
linker. That includes the ones on the command line: `OTHER_SWIFT_FLAGS=-DX` does not reach a macro,
as it does in Xcode. A macro needs both SDKs, for devices and for the simulator, as `paron sdk pack`
has them. With only one of them, the build stops and says so. The macros of Apple's own frameworks
come from [another place](SWIFT.md#the-macros).

### Binary targets

A `binaryTarget` of a package is an XCFramework, in the folder of the package or from the network.
Swift Build takes the part for the platform out of it, as in Xcode. These apps have the same files
as the ones of Xcode, except the signatures of bundles without code. They show the same screen in the
simulator, and also build for a device, where Apple's `codesign --verify --deep --strict` accepts them:

| App | Its binary targets |
| --- | --- |
| `SwiftBuild/Binaries` | A dynamic framework, static libraries in C and in Swift, and an XCFramework in a zip |
| One with [Lottie](https://github.com/airbnb/lottie-spm) 4.6.1 | A dynamic framework in Swift, from the network |
| One with [GoogleAppMeasurement](https://github.com/google/GoogleAppMeasurement) 13.2.0, a part of Firebase | Three static frameworks in Objective-C, from the network |

* **Signatures.** In many XCFrameworks, the code for a device has no signature. `paron` adds one,
  as `codesign` does, also to the part for a 32-bit iPhone in an older one.
* **`unzip`.** The package manager needs it for a zip. On Ubuntu, `apt install unzip` has it. Without
  it, the build stops and names it.
* **Letter case.** Code can write `<openssl/ssl.h>` for a header of `OpenSSL.framework`, because a Mac
  finds the folder in any case. On Linux, clang gets a list of the frameworks of the project and its
  packages that it reads without the case (`-ivfsoverlay`). The headers in `usr/include` of the SDK
  whose names have a capital letter are in it too, for `<endian.h>`, which is `Endian.h`. They are in
  a folder that is only in the list and comes last (`-idirafter`), so the modules of the SDK stay the
  same ones. The list also has the search paths of the targets, where CocoaPods puts the frameworks of
  the pods.
* **Errors.** A wrong checksum stops the build, and so does an XCFramework without a part for the
  platform, with the message of Xcode.

A manifest is a program for the computer that builds, so in Xcode `#if os(macOS)` is always true
there, and so is `#if canImport(Darwin)`. `paron` gives it the same answers on Linux, and a package
then has the same targets as in Xcode. `canImport` of another module, such as AppKit, still has the
answer of Linux, because the manifest has to compile there.

## App Intents

An app describes its intents for Siri, Shortcuts and Spotlight in `Metadata.appintents`. The Swift
compiler writes the values that the code gives them, such as a title, into a `.swiftconstvalues` file.
Swift Build then calls `appintentsmetadataprocessor`, which makes files of JSON from it. In the
place of that tool, `paron` does the work (`crates/paron/src/app_intents`).

* **An intent** has its title, description, modes, authentication and result, and the parameters with
  their default values, ranges and options. The `parameterSummary` is there too, with its conditions.
  With `allowedExecutionTargets` of iOS 27, it also says if it runs in the app or in an extension. A
  query, an entity and an enum can say that too.
* **A value** is a text, a number, a date, a URL, an enum, an entity, or one of the types that all apps
  have: a file, a person, a place, an amount of money, a duration and others (`system_types.rs`). It
  can also be a measurement, such as a length, with its unit. A list or a set of them works too.
  `content_types.txt` has the names of the kinds of files, such as `.pdf`, and `units.txt` has the
  units, with the numbers and symbols that Apple's tool gives them.
* **An intent with a special use** says so: the settings of a widget, a control or a Focus; one that
  opens, deletes, sets, finds or plays something; and one that starts a Live Activity, a sound or a
  workout. The system then offers it in that place.
* **An enum** has its name, and the titles and pictures of its cases.
* **A `@UnionValue`** has the types that its value can have, and the names of its cases. A default
  value is there when it is a literal that only one case can have, as in Apple's description. Two of
  them that have each other are in the order of their names. With a letter such as `Ø`, `Æ` or `ß`
  in a name, that order can be another one than Apple's.
* **An entity** has its name and its properties, and says if the system can index it or open it by
  its address, and if it is a file.
* **A query** has the entity that it finds, and the properties to search and sort by. Shortcuts makes
  a Find action from them. An `IntentValueQuery` finds something from a value, such as a text, a
  person, or what the camera sees. The build stops when the user cannot open what a query for the
  camera finds, as with Apple's tool.
* **A type with one of Apple's schemas**, such as `@AppIntent(schema: .system.searchInApp)`, names the
  schema, so that Siri knows what it is. For an app that starts at iOS 18, the names of its entities,
  enums and properties come from the system, as with Apple's tool. The build stops when the type
  misses a parameter, a property or a case that its schema needs, when one of them or the result has
  another type, when a parameter that the schema does not have is needed, and when two types have one
  schema. It also stops when Siri cannot find an entity of a parameter by a text, and when the type
  breaks a smaller rule, such as the key of a property for Spotlight or the kinds of files that a
  parameter takes.
  `crates/paron/src/app_intents/schemas.txt` has all schemas, and `scripts/record-app-schemas.py`
  makes it with Apple's macros and tool.
* **An App Shortcut** has its phrases, title, picture and parameters, so that people find it in
  Shortcuts, Spotlight and Siri without any setup. `appshortcutstringsprocessor` checks the
  translations of the phrases in `AppShortcuts.strings` or `AppShortcuts.xcstrings`, and `paron` does
  that work too.
* **A framework or a package** has intents of its own, and an `AppIntentsPackage` names it. A
  framework has a description in its folder. The one of a static library or a package is also in the
  description of the app, because its code is in the app. An intent can use the types of both.
* **What `paron` does not know yet** gets a warning with its place in the code, and the app works
  without it. An intent that needs it is not in the description at all, so that Shortcuts never
  shows an intent that is only half right. Three things are left out alone: a `parameterSummary`, so
  that Shortcuts shows the parameters in a list, a property of an entity, and the
  `transferRepresentation` of an entity.
* **What Apple's tool refuses** stops the build, with the same message. A title that is not a literal
  is an example. Two private types with the same name in two files stop it too, and so do two types
  with one name in different functions. Apple's tool mixes them up, and then one of them does not
  work.

`scripts/record-app-intents.sh` calls Apple's tools for the examples in `fixtures/AppIntents` and
`fixtures/AppShortcuts`. The tests compare the results of `paron` with that record.

## What does not work

* **Plug-ins and traits of Swift packages.** A plug-in that a target of the project uses does not
  run, with a warning. One that a package uses for itself runs. Its program can be one of the package,
  in a binary target, or on the computer, and must be for the computer that builds. On Linux, such a
  program has no modules of a Mac. For `import SQLite3`, install `libsqlite3-dev` and write
  `/usr/include/SQLite3/module.modulemap` with
  `module SQLite3 [system] { header "/usr/include/sqlite3.h" link "sqlite3" export * }`.
  A project that names the traits of a package stops with an error.
* **A part of the App Intents**, with a warning ([more](#app-intents)).
* **`-showBuildSettings` shows fewer settings than Xcode.** `paron` reads them from the project
  itself, and leaves out most defaults of Xcode.
* **Some scripts of a scheme** do not run, with a warning ([more](#the-scripts-of-a-scheme)).
* **Projects for a Mac**, and command line tools. The build stops.
* **Texts without a named encoding.** Swift Build finds the encoding only on a Mac, and stops on
  Linux. Our change takes UTF-8, or UTF-16 and UTF-32 with a byte-order mark. The texts of a string
  catalogue need it, because the project can't name the encoding of a file that the build makes.
* **The order of the files in a synchronized folder.** Xcode sorts them as the Finder does, and
  `paron pif` by the bytes of their names.
* **A file that a target takes from the folder of another target, and that is not there.** Xcode stops
  the build, and `paron` leaves the file out with a warning.
* **iOS versions without the Swift libraries.** The tool that copies them into an app is not tried.
* **Metal and the other files that need a compiler of Apple.** The build stops, and
  then names the files that can be the reason, each with its compiler and its target.
* **An app that has only an extension for Messages.** The build stops before it starts.
* **The check of a module** (`ENABLE_MODULE_VERIFIER`) needs a tool of Xcode. It is off, with a
  warning.
* **A deployment target before iOS 15** stops the build, as in Xcode 27.
* **A launch screen with a part that `paron` does not know.** The app gets an empty one, with a
  warning. Any other storyboard like that stops the build.
* **Watch apps.** `paron pif` leaves them out of the app for the phone, with a warning.
* **The name of a file in other upper and lower case letters than in the project.** `paron pif`
  finds the file and corrects the settings that name one. Swift Build copies it into the app with
  the name on the disk, and Xcode with the one in the project. A warning names the file.
* **A folder with an accent in its name, inside a folder that the app gets as a whole.** It has the
  form of the disk in the app ([more](#names-with-accents)). An app opens it by both forms.
* **A folder with an accent in its name that a Swift package copies.** It has the form of the disk
  too. When `é` is one character there, `Bundle` does not find the folder by its name.

## Names with accents

`é` can be one character, or an `e` and an accent of its own. A Mac finds a file by both forms, and
Linux only by the one that the disk has. In the app, the form counts: `Bundle` only finds the names
with accents of their own. So `paron` gives each resource the name that Xcode 27.2 gives it:

| The resource | Its name in the app |
| --- | --- |
| A file of a synchronized folder | With accents of their own |
| A folder, a storyboard, a xib, a Core Data model or a string catalogue | With accents of their own |
| Any other file that the project lists, and a texture atlas | As the project has it |

`Bundle` then does not find a file from the last row whose name in the project has the accent and the
letter as one character. This is so in an app from Xcode too.

Swift Build names a result after its source. Where the disk of Linux has another name, `paron pif`
finds the file, and a build gives Swift Build a link to it with the name for the app, in the folder
`names` of the build.

Linux can have two files in one folder whose names differ only in this form. A Mac cannot, so they stop
the build when they are in a synchronized folder.

## Apps of other people

Of the 74 app targets of 12 open source projects, 72 build on Linux for the simulator. The
deployment target was 15.0 for projects with an older one. NetNewsWire needs `-scheme`, because a
[script of its scheme](#the-scripts-of-a-scheme) writes a source file. Blear calls SwiftLint, and for
this count `swiftlint` was a program that does nothing. Two are not in the 72:

* **BetterRest** of Hacking with Swift has a Core ML model, which `paron` does not compile yet.
* **The demo of Kingfisher** needs the library from its workspace. The count uses `-project`, and that
  stops in Xcode too. With `-workspace`, `paron` builds it on Linux.

On 2026-12-25, Swift Build built 52 of the 74, and the engine that `paron` had before built 49. Since
then, 20 more build with new parts of `paron`, such as storyboards.

Swift Build itself sometimes crashes, in the Swift library that waits for the output of other programs.
Sometimes a script does not start (`Text file busy`), because its file is still open for writing in
another program that Swift Build starts at the same moment. The next build goes on where that one
stopped, so `paron` starts Swift Build once more, with a warning.

### The apps of `real-apps`

The folder [`real-apps`](../real-apps) has more apps, and says for each where its sources are and what to
do before a build. On 2026-12-31, all of them were built on Linux for the last time: 33 of 40. These
seven stopped there:

* **Ice Cubes and Wikipedia** use macros of Apple that are only for a Mac.
* **Pocket Casts and Open edX** call SwiftGen in a script, and they bring it only for a Mac. The script of
  Pocket Casts also needs the shell of a Mac. Xcode 27.2 refuses the code of Open edX too.
* **KeePassium** imports CoreNFC in an app extension.
* **Simplenote** has a data model in the oldest format, and includes a file whose name has other letters
  in upper case.
* **Standard Notes** does not build with Xcode 27.2 either.

Now they are built every Sunday, but [on a Mac](#all-apps-on-the-macs-of-github), and only four small
ones [on Linux too](#small-apps-on-linux): Actual Budget, Clendar, Phonetic and Seafile. A new fault that
only Linux has can stay unseen in the others.

## What it costs

* Swift Build is 8.5 MB to download, and 49 MB on the disk.
* All apps share the compiled modules of the SDK, in `~/.cache/paron/swift-build`. They needed
  720 MB for our test apps, for the simulator and for devices.
* Other options for the compiler, such as the macros of a project or the version of Swift, need
  other modules, about 60 MB for each set. Swift Build removes the ones of C that nothing used
  for four days. `paron` has a limit for all of them
  ([`LIMIT`](../crates/paron/src/swift_build/modules.rs)): a build that finds more, and no other
  build that uses them, removes them all, says so, and compiles the ones that it needs again.
* On a Mac, the path of Swift Build's list of the files in the SDK is a part of the names of the
  modules. `paron` has one list for all apps, so that they find the same modules.
* The build needs `llvm-21` for `dsymutil`, `llvm-lipo`, `llvm-strip` and others.
* `paron` passes on the messages of Swift Build, so that it does not see the terminal: clang adds the
  width of a terminal to its arguments, and then the shared modules do not match.
* The first build of an app is slow, because Swift Build compiles the modules of the SDK. Later ones
  are fast:

| `HelloSwiftUI`, 3 processors | Time |
| --- | --- |
| First build, no modules yet | 35 to 55 s |
| All again, with the modules | 1.6 s |
| One file changed | 1.5 s |
| Nothing changed | 0.5 s |

## How it works

* `paron pif <project or workspace>` writes the description that Swift Build reads, and that Xcode
  makes too: `xcodebuild -dumpPIF` shows it. The tests compare the two. The projects that a project
  refers to are in it as well, and its Swift packages, which come into the folder that
  `--packages` names.
* `paron tools <folder>` writes a toolchain, a folder where `paron` has the names of the tools of
  Xcode. Started by the name of a tool, it takes the arguments of that tool, and stops at one that
  it does not know. Swift Build finds the toolchain by the variable `EXTERNAL_TOOLCHAINS_DIR` and
  the setting `TOOLCHAINS`, and clang finds the linker by `COMPILER_PATH`. The toolchain has a link
  to Swift Build, so that a script can build with its `xcodebuild`.
* `paron xcodebuild build` puts these two in
  `Build/Intermediates.noindex/Paron.build`, adds the settings that Linux needs, starts Swift Build
  and prints its messages. The comments in
  [`swift_build/mod.rs`](../crates/paron/src/swift_build/mod.rs) say why each setting is needed.
* The open clang follows its newest rules for the names of C++ functions and for where they get their
  arguments. Apple's clang still has the rules of clang 4, so a C++ library from Xcode would not link,
  or would crash the app. `paron` gives clang, and the clang inside the Swift compiler, the option
  `-fclang-abi-compat=4.0`, which makes both the same. `scripts/record-cxx-abi.sh` writes what Apple's
  clang makes of `fixtures/CxxAbi`, and a test compares it. Four smaller defaults are the ones of
  Apple's clang too, with the reasons in [`clang.rs`](../crates/paron/src/clang.rs): two C files can
  share a variable without a value, a C++ function can end without its `return`, a cast to a final
  class works between libraries, and `delete` calls the function without a size.
* Swift Build finds an SDK in a folder `iPhoneOS.platform`, as in Xcode. `paron` makes that folder
  in `~/.cache/paron/swift-build`, with a link to the SDK.

### The tools

| Tool | What `paron` does |
| --- | --- |
| `ibtool`, `actool`, `xcstringstool` | The work itself |
| `momc`, `mapc`, `intentbuilderc` | The work itself. `scripts/make-mapping-models.py` makes the mapping models of the fixtures and writes what Apple's `mapc` makes of one. `scripts/record-intent-definitions.sh` writes what Apple's `intentbuilderc` makes of the definitions in `fixtures/IntentDefinitions`. Tests compare both |
| `ld` | Calls `ld64.lld`. That one can't join object files into one (`-r`), so `paron` writes an archive with the name of the object file, and the last link takes all of it. With `-dead_strip`, a symbol that two files have is only a warning when at most one of them is there in any case, as for Apple's linker. An object is, and so is a file of a library with `-force_load` or `-all_load`, or one with Objective-C or Swift types and `-ObjC`. The program uses the first one in the command: `paron` marks the symbol as weak in a copy of the others, and links again. When more than one file of a library has the symbol, `paron` finds which of them Apple's linker takes, and hides the others from the linker of LLVM. It only looks when the linker of LLVM finds a duplicate. When that one takes a single file and Apple's linker would take two, there is no warning, and the program has the definition of the file that was taken. It also does not count the names that a dynamic library passes on from another one, which matters only when that library is before the static one in the command. When nothing uses the symbol, there is no message. A file for the optimizer of LLVM (`-flto`) that is not the first one is an error here, and only a warning on a Mac. On a Mac, a program for macOS goes to the linker of the system |
| `libtool`, `lipo`, `dsymutil`, `strip`, `bitcode_strip` | Calls the tool of LLVM, with the options that it knows. `lipo -remove`, which the scripts of CocoaPods call, is the work of `paron` |
| `cc` | Calls `clang` when there is a `-target`, as in the step of Swift Build that preprocesses an `Info.plist` (`INFOPLIST_PREPROCESS`). Without one it is the `cc` of the computer, for the scripts of a project |
| `codesign`, `derq` | Signs, and writes entitlements in the binary form |
| `xcrun` | Starts a tool by its name, or finds it (`--find`), for the scripts of a project. `--sdk` takes `iphoneos`, `iphonesimulator` or a path, and `--show-sdk-path` and `--show-sdk-version` print it. With an SDK, `cc`, `clang` and the ones for C++ make code for that SDK. With `--sdk macosx` the program is for the computer that builds, as `xcrun --sdk macosx swift Script.swift` in a script. The SDK of macOS itself is only on a Mac, so elsewhere `--show-sdk-path` stops for it |
| `xcodebuild` | Does what `paron xcodebuild` does, for scripts that make an XCFramework or build a package. `-version` prints the Xcode that the SDK comes from, which the scripts of React Native read |
| `command` | Starts or finds a program as the shell does. On a Mac it is also a program, and `pod install` of React Native calls it |
| `PlistBuddy` | Reads and changes a property list, for the scripts of a project. `scripts/record-plist-buddy.sh` writes what Apple's program answers to the commands in `fixtures/PlistBuddy`, and a test compares it. `Print` has the keys of a dictionary in alphabetical order, and a date in UTC. `Set` and `Add` stop at a date. `ls` and `cd`, which the help of Apple's program does not name, are not there |
| `genstrings` | Writes the `.strings` files for the texts that a program looks up. `scripts/record-genstrings.sh` writes what Apple's program makes of the sources in `fixtures/genstrings`, and a test compares it. Two keys that differ only in capital letters have a fixed order here, and a quote in a `value:` with several lines gets its backslash, which Apple's program forgets. It does not take `-SwiftUI`, `-a`, `-d`, `-encoding` and `-macRoman`, and stops there |
| `ditto` | Copies a file or a folder, and makes the folders for it, for the scripts of a project. It takes no option |
| `exutil` | Writes the extension point that an extension of ExtensionKit is for, and the ones that an app has for others, from what the Swift compiler knows of the code. A mistake has the message of Apple's tool. `scripts/record-extension-points.sh` writes what Apple's tool makes of the code in `fixtures/ExtensionPoints`, and a test compares it. Two things are different on purpose. `generate-appextension-plist` stops at a file that it cannot read, where Apple's writes an empty list. With a mistake in each of two files, only the first one is shown |
| `copypng` | Copies the picture. iOS also reads one that is not made smaller |
| `embeddedBinaryValidationUtility` | Compares the identifiers and versions of an extension and its app, as Apple's tool does, but not the signatures |

### Our changes

Each one is a file in [`docker/swift-build`](../docker/swift-build), for something that Swift Build
knows only on a Mac:

| File | What it changes |
| --- | --- |
| [`text-encoding.patch`](../docker/swift-build/text-encoding.patch) | Texts without a named encoding |
| [`mach-o.patch`](../docker/swift-build/mach-o.patch) | Static frameworks |
| [`derq.patch`](../docker/swift-build/derq.patch) | `derq` comes from the toolchain, and not from `/usr/bin` |
| [`team.patch`](../docker/swift-build/team.patch) | The entitlements and the `Info.plist` get the team |
| [`signed.patch`](../docker/swift-build/signed.patch) | A signed extension keeps its signature when the app gets its copy |

## Get Swift Build

The [download of Paron for Linux](https://paron.dev/docs/install/) has it already. You need this only
when you build Paron yourself.

`paron` needs one version of Swift Build, `6.4.4-2`: the source of `swift-6.4.4-RELEASE` with the
changes in [`docker/swift-build`](../docker/swift-build). It looks in two places, and
`paron doctor` says what it found:

1. the folder in the variable `PARON_SWIFT_BUILD`;
2. `../lib/paron/swift-build`, from the folder of the `paron` program.

GitHub compiles it for ARM and Intel processors when one of its files changes
([workflow](../.github/workflows/swift-build.yml)). The archives are in the pre-release
[`swift-build-6.4.4-2`](https://github.com/matinzd/paron/releases/tag/swift-build-6.4.4-2), and
`tar` unpacks them as below. To compile it yourself instead, in the container of
`make docker-shell`:

```sh
scripts/build-swift-build.sh build
mkdir -p target/lib/paron
tar -C target/lib/paron -xf build/swift-build-*.tar.xz
```

On a Mac, the same script makes the folder itself, with the Swift of Xcode. It takes about six
minutes on a computer with ten cores:

```sh
scripts/build-swift-build.sh target/lib/paron
```

The programs have SQLite in them, and use the libraries of the Swift toolchain that is installed. The
ones of GitHub need glibc 2.35 or newer, as in Ubuntu 22.04. The folder `licenses` has the licence
of each part and our changes.

## The tests

They build the example apps and compare the files in them with a list that Xcode made
([`files.txt`](../fixtures/SwiftBuild/files.txt)), sign and archive an app with an extension, and
build a test bundle and the apps of `HelloPods`. On a Mac, Xcode makes the list and `HelloPods` again. The
others need Swift Build and the SDKs, so GitHub runs them only on a Mac, which has the SDKs in Xcode. Without the
SDK for a device or the libraries for tests, the tests that need these do nothing. In the container of `make docker-shell`, with Swift Build as
above:

```sh
IPHONESIMULATOR_SDK=/path/to/iPhoneSimulator.sdk IPHONEOS_SDK=/path/to/iPhoneOS.sdk \
    PARON_SWIFT_BUILD=$PWD/target/lib/paron/swift-build \
    cargo test -p paron --test swift_build -- --nocapture
```

`paron sdk prepare` makes the SDK that fits in a container.

On a Mac with Xcode 27.2, Rust and the `llvm` of Homebrew, with Swift Build as above and a simulator
that is on:

```sh
. scripts/tools-of-linux.sh
make test
```

## The comparison with Xcode

[`scripts/compare-with-xcode.sh`](../scripts/compare-with-xcode.sh) builds the example apps on a Mac, each
with `paron` and with Xcode. It opens both in a simulator and compares them:

* the files, and the values in the property lists and texts;
* the objects and values of the nibs, and the images, colours and icons of a catalogue;
* what a program loads, exports and needs, and its entitlements;
* the signature, and each pixel of the first screen below the clock.

```sh
. scripts/tools-of-linux.sh
scripts/compare-with-xcode.sh target/compare
```

The result is `target/compare/report.html`, with the screens side by side. The differences that are
accepted are in [`known-differences.tsv`](../crates/inventory/known-differences.tsv), each with its
reason. Any other difference is an error. A line that nothing needs any more is one too, so that the
list stays true.

GitHub does this and runs all tests on a Mac when a pull request changes the code
([workflow](../.github/workflows/xcode.yml)). The page of the run has the report. This `paron` works as
on Linux, with its own engine and tools and the linker of LLVM. Three things are only on Linux, so
this does not test them: the Swift compiler for Linux, the macros that `paron` adds to it, and a disk
where the case of the letters counts.

Three apps of others are compared in the same way ([workflow](../.github/workflows/real-apps.yml)): Bark,
Thunderbird, and a new app of React Native. The first two have a fixed commit. The new app is made each
time, so its libraries can change. This runs the scripts of these projects, so the script does it only
on the Macs of GitHub, which are thrown away afterwards.

### All apps on the Macs of GitHub

Every Sunday, the same workflow builds each app of [`expected.tsv`](../real-apps/expected.tsv) with
`paron` on a Mac of its own, and opens it in the simulator of iOS 27. It is an error when an app gives
another result than the list says, stops after its start, or shows nothing. When an app builds that has
stopped before, or stops with another error, the list has to change. The page of the run has a table and
the first screens.

`paron` builds there with its own engine, as in the comparison, and the job stops when Apple's linker
made the app. iOS 27 stops an app without scenes that is built with its SDK, also one from Xcode. Such an
app has `scenes=no` in its file, and is opened as one that is built for iOS 26.

```sh
gh workflow run real-apps.yml -f apps='Bark Tinode'   # some apps, at any time
```

With `xcode=true`, Xcode builds each app too, from the same folder, and the first screens are compared:

```sh
gh workflow run real-apps.yml -f apps='Bark Tinode' -f xcode=true
```

Some apps show another picture each time, such as an animation, a date or something from the network. So
both apps are opened three times, in turn, with nothing left from the start before. A pixel counts as
different when the app of Xcode shows the same colour there each time, and the app of `paron` never does.
An app that is built [in Linux](#small-apps-on-linux) is compared with one that Xcode builds on the Mac.
The table of the run has the result for each app. It is no error, because a person has to look at the
cause. `report.html` in the results of an app has the differences between the files of both. There is none
when the app of Xcode cannot be installed or started.

On 1 and 2 January 2027, I compared the 37 apps that build, and looked at each pair of first screens:

* **36 apps look the same as with Xcode.** The edges of some vector drawings differ by a few shades
  that only a program sees. Animations and pictures from the network differ with each start, with
  Xcode too. Rocket.Chat stays on its splash screen in both builds, so it proves less than the others.
  In some starts, the simulator shows the black island at the top, with the builds of both tools.
* **Seafile has nothing to compare with.** Xcode cannot build it for the simulator, because a library in
  it is only for a real iPhone.
* **The comparison found four faults, which are fixed:** settings with `true` or `false` in
  storyboards, translations that several targets share, entitlements that are only for a Mac, and
  storyboards without Auto Layout. Most of them were only in the files, not on the first screen.

These are builds of `paron` on a Mac, with the engine, the tools and the linker that it uses on Linux. The
[three things](#the-comparison-with-xcode) that are only on Linux are not tested. So this does not show that
builds on Linux look the same. That is known only for three of the
[small apps](#small-apps-on-linux): Actual Budget, Clendar and Phonetic.

### Small apps on Linux

Apple's terms do not permit the SDK on a computer of another make ([more](APPLE.md)), so the Linux
machines of GitHub cannot build an app. A Mac of GitHub can run Linux, and the SDK stays on it:

1. A Linux machine makes a disk with Linux, `paron` for Linux, Swift Build and the tools of the apps, from
   [`real-apps/Dockerfile`](../real-apps/Dockerfile). No SDK is in it.
2. The Mac packs the SDK of its own Xcode with `paron sdk pack`, and starts Linux from the disk with QEMU.
   `paron` builds the app there as on any Linux.
3. The Mac opens the app in the simulator, as above, and is thrown away with the SDK.

These Macs cannot start a virtual machine with the help of the processor, so QEMU imitates one. Phonetic
takes 41 minutes there, and less than one on the same Mac without Linux. Actual Budget takes almost two
hours. So only the four small apps are built like this every Sunday, after the others. None of them uses
React Native: its compiler for JavaScript, Hermes, has only a program for x86 on Linux, and this Linux is for
arm64 and has no emulator for x86 programs. So a new React Native app stopped there at that step, 80 minutes
after its start.

```sh
gh workflow run real-apps.yml -f apps=Phonetic -f linux=Phonetic   # on the Mac, and in Linux
```
