---
title: Build an app
description: Turn an Xcode project into an app, with the options of xcodebuild.
order: 20
group: Start
---

## Build for a device

```sh
paron xcodebuild -project MyApp.xcodeproj -target MyApp -configuration Debug \
    -sdk iphoneos build
```

<pre class="pn-terminal" tabindex="0"><span class="ok">** BUILD SUCCEEDED **</span></pre>

The app is `.build/Build/Products/Debug-iphoneos/MyApp.app`, beside the project. With another configuration, that is the start of the folder's name. Use `-derivedDataPath` for another folder.

Without `-sdk`, the project chooses the platform.

On Linux, the engine is [Swift Build](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md), the one inside Xcode. On a Mac, Paron calls the `xcodebuild` of your Xcode.

## Check a project first

See everything that Paron does not support in a project, without a build:

```sh
paron check -project MyApp.xcodeproj -scheme MyApp
```

<pre class="pn-terminal" tabindex="0">MyApp (Debug) with paron 0.1.0, without Xcode

These stop the build:

* MyApp/Sleep.mlmodel needs `coremlc`, which produces a .mlmodelc (in target 'MyApp')</pre>

You need no iOS SDK for this, and no file changes. The code itself is not compiled, so the compilers can still find errors.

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

- Both project formats: `project.pbxproj` and the newer `project.xcproj` of Xcode 27.
- `.xcconfig` files, with `#include` and `$(inherited)`.
- Swift, Objective-C, C, C++, Objective-C++ and assembly.
- Swift packages in a folder or from a git address, with their dependencies and resources.
- A workspace: `-workspace MyApp.xcworkspace -scheme MyApp`.

## When something is not supported

The build stops and names it, or prints a warning if the app still works without it.

<pre class="pn-terminal" tabindex="0"><span class="muted">$</span> paron xcodebuild -project MyApp.xcodeproj -showTestPlans
<span class="error">xcodebuild: error:</span> unsupported option '-showTestPlans'</pre>

The [known limitations](limitations.md) list what stops a build and what gives a warning.
