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

<pre class="pn-terminal" tabindex="0">    Built <span class="muted">.build/MyApp/</span>MyApp.app for MyApp
<span class="ok">** BUILD SUCCEEDED **</span></pre>

The app is in the folder `.build`, beside the project. Use `-derivedDataPath` for another folder.

Without `-sdk`, Paron builds for the computer that it runs on. That is for command line tools, not for iOS apps.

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

- **A scheme.** `-scheme MyApp` reads the scheme, shared or personal, and builds the first target that it runs. The other targets of the scheme give a warning.
- **A configuration.** Paron uses `Debug` when you do not name one, also when the scheme or the project has another default. Use `-configuration Release` for a release build.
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
- Swift packages in a folder or from a git address, if they have no dependencies and no resources.

A workspace (`-workspace`) is not supported yet, so projects with CocoaPods do not build.

## When something is not supported

The build stops and names it, or prints a warning if the app still works without it.

<pre class="pn-terminal" tabindex="0"><span class="muted">$</span> paron xcodebuild -workspace MyApp.xcworkspace build
<span class="error">xcodebuild: error:</span> unsupported option '-workspace'</pre>

The [known limitations](limitations.md) list what stops a build and what gives a warning.
