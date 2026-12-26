---
title: What works
description: The parts of an Xcode project that Paron builds today.
order: 90
group: Reference
---

On Linux, Paron builds with [Swift Build](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md), the engine inside Xcode. On a Mac it calls your Xcode, which does all of this.

| Part | What Paron does on Linux |
| --- | --- |
| Projects | Reads `.pbxproj` and `.xcproj`, `.xcconfig` files, folders that Xcode keeps in step with the disk, and workspaces |
| Languages | Swift, Objective-C, C, C++, Objective-C++ and assembly. Swift and Objective-C can use each other |
| Build settings and build rules | The ones of Xcode, by Swift Build |
| Libraries and frameworks | Builds, links, copies and signs them. Also takes an `.xcframework` |
| App extensions and widgets | Builds them into the app |
| Swift packages | Local ones and those from git, with dependencies, resources and XCFrameworks (binary targets) |
| CocoaPods | Builds pods as frameworks and as static libraries, and runs the scripts of `pod install` |
| Shell scripts | Runs them in their place in the build, and skips one whose files did not change |
| String catalogues | Compiles `.xcstrings` for each language |
| Names of resources in code | `Image(.photo)`, `Color(.brand)` and `Text(.welcome)` have the names that Xcode gives them |
| Asset catalogues | Compiles images, colours and the app icon. **Experimental** |
| Storyboards and xibs | Compiles common views, controls, constraints and segues. **Experimental** |
| Second builds | Compiles only what changed |
| Signing | With an Apple Development certificate, or ad-hoc |
| Devices | An app that was built and signed on Linux runs on an iPhone |
| Simulator | Builds for it. A Mac runs the app |
| Tests | Builds unit tests. A Mac runs them in the simulator |
| Archives | Writes an `.xcarchive` with `.dSYM` files, and an `.ipa` file |

What does not work is in [Known limitations](limitations.md).
