---
title: Build an app
description: Turn an Xcode project into an app, with the options of xcodebuild.
order: 20
group: Start
---

## Build for a device

```sh
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos build
```

<pre class="pn-terminal" tabindex="0"><span class="ok">** BUILD SUCCEEDED **</span></pre>

On Linux, the app is `.build/Build/Products/Debug-iphoneos/MyApp.app`, beside the project. On a Mac it is `.build/MyApp/MyApp.app`. Use `-derivedDataPath` for another folder.

Without `-sdk`, the project chooses the platform on Linux. On a Mac, Paron then builds for the Mac. That is for command line tools, not for iOS apps.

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

- **A scheme.** `-scheme MyApp` reads the scheme, shared or personal, and builds its targets. On a Mac it builds only the first one, with a warning for the others.
- **A configuration.** Without `-configuration`, Paron takes the one that the scheme runs with. With `-target`, it takes the default of the project.
- **A build setting.** Put it at the end, as with `xcodebuild`:

```sh
paron xcodebuild -project MyApp.xcodeproj -target MyApp -sdk iphoneos \
    build IPHONEOS_DEPLOYMENT_TARGET=17.0
```

The libraries and frameworks of the project that a target uses are built first.

## What Paron reads

- Both project formats: `project.pbxproj` and the newer `project.xcproj`.
- `.xcconfig` files, with `#include` and `$(inherited)`.
- Swift, Objective-C, C, C++, Objective-C++ and assembly.
- Swift packages in a folder or from a git address. On a Mac, only those without dependencies and resources.
- On Linux, a workspace: `-workspace MyApp.xcworkspace -scheme MyApp`.

## When something is not supported

The build stops and names it, or prints a warning if the app still works without it.

<pre class="pn-terminal" tabindex="0"><span class="muted">$</span> paron xcodebuild -project MyApp.xcodeproj -showTestPlans
<span class="error">xcodebuild: error:</span> unsupported option '-showTestPlans'</pre>

The [known limitations](limitations.md) list what stops a build and what gives a warning.
