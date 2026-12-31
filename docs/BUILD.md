# Build an app

Turn an Xcode project into an app, with the options of xcodebuild.

## Build for a device

```sh
paron xcodebuild -project MyApp.xcodeproj -target MyApp -configuration Debug \
    -sdk iphoneos build
```

<pre class="pn-terminal" tabindex="0"><span class="ok">** BUILD SUCCEEDED **</span></pre>

The app is `.build/Build/Products/Debug-iphoneos/MyApp.app`, beside the project. With another configuration, that is the start of the folder's name. Use `-derivedDataPath` for another folder.

Without `-sdk`, the project chooses the platform.

On Linux, the engine is [Swift Build](SWIFT_BUILD.md), the one inside Xcode. On a Mac, Paron [calls your Xcode](#on-a-mac).

## Check a project first

See everything that Paron does not support in a project, without a build:

```sh
paron check -project MyApp.xcodeproj -scheme MyApp
```

<pre class="pn-terminal" tabindex="0">These stop the build:

* MyApp/Sleep.mlmodel needs `coremlc`, which produces a .mlmodelc (in target 'MyApp')</pre>

You need no iOS SDK for this, and no file changes. The report has two lists: what stops a build, and what gives a warning. Its paths start at the folder of the project, so you can put it in an issue.

It does not look at everything:

- **The code is not compiled.** The compilers can still find errors, such as [a macro that is missing](SWIFT.md#the-macros).
- **Swift packages are not downloaded.** The report says so when the project has some.
- **A part of a storyboard that is not supported can hide another one** inside it. That one shows after the first is gone.
- **The computer is not checked.** `paron doctor` does that. Only an SDK that is damaged, or that is not where you say, is in the report.

On a Mac, the report is about a build with Swift Build, as on Linux. Xcode has none of these limits.

## Look at a project

List the targets and the configurations:

```sh
paron xcodebuild -project MyApp.xcodeproj -list
```

See the build settings of a target:

```sh
paron xcodebuild -project MyApp.xcodeproj -target MyApp -showBuildSettings
```

## Choose what to build

- **A scheme.** `-scheme MyApp` reads the scheme, shared or personal, and builds its targets.
- **A configuration.** Without `-configuration`, Paron takes the one that the scheme runs with. With `-target`, it takes the default of the project.
- **A build setting.** Put it at the end, as with `xcodebuild`:

```sh
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos \
    build IPHONEOS_DEPLOYMENT_TARGET=17.0
```

The libraries and frameworks of the project that a target uses are built first.

## What Paron reads

[What works](FEATURES.md) lists the kinds of files, targets and packages.

Both project formats work: `project.pbxproj`, and the newer `project.xcproj` of Xcode 27. A project with both is an error, as in Xcode. A key that Paron does not know stops the build with its name and its place in the file.

A workspace needs a scheme:

```sh
paron xcodebuild -workspace MyApp.xcworkspace -list
paron xcodebuild -workspace MyApp.xcworkspace -scheme MyApp \
    -destination 'generic/platform=iOS' build
```

## On a Mac

`build`, `archive` and `-showBuildSettings` call the `xcodebuild` of Xcode with the same arguments, so an app is the one that Xcode builds. `paron test` builds the same way. The products go into the same folder as on Linux. A few options are different:

- `--sdk-root`, `--identity`, `--profile` and `--certificate-chain` stop with an error. Xcode uses its own SDK, and signs with the keychain and the settings of the project.
- `--team` becomes the setting `DEVELOPMENT_TEAM`.
- `archive` needs `-scheme`, as with Xcode. `--ipa` works too.

`-list` and `clean` are the work of Paron itself, as on Linux. With [Swift Build](SWIFT_BUILD.md) beside `paron` or in `PARON_SWIFT_BUILD`, so is everything else.

## When something is not supported

The build stops and names it, or prints a warning if the app still works without it.

<pre class="pn-terminal" tabindex="0"><span class="muted">$</span> paron xcodebuild -project MyApp.xcodeproj -showTestPlans
<span class="error">xcodebuild: error:</span> unsupported option '-showTestPlans'</pre>

The [known limitations](LIMITATIONS.md) list what stops a build and what gives a warning.
