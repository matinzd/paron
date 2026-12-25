---
title: What works
description: The parts of an Xcode project that Paron builds today.
order: 90
group: Reference
---

| Part | What Paron does |
| --- | --- |
| Projects | Reads `.pbxproj` and `.xcproj`, `.xcconfig` files, and folders that Xcode keeps in step with the disk |
| Languages | Swift, Objective-C, C, C++, Objective-C++ and assembly. Swift and Objective-C can use each other |
| Build settings | Gives the compilers and the linker the arguments that Xcode 27.2 gives |
| Libraries and frameworks | Builds those of the project first, then links, copies and signs them. Also takes an `.xcframework` that contains frameworks |
| Swift packages | Local ones and those from git. On a Mac, only those without dependencies and resources |
| Workspaces | Builds the targets of a scheme, on Linux |
| Shell scripts | Runs them in their place in the build, and skips one whose files did not change |
| String catalogues | Compiles `.xcstrings` for each language |
| Asset catalogues | Compiles images, colours and the app icon. **Experimental** |
| Storyboards and xibs | Compiles common views, controls, constraints and segues. **Experimental** |
| Second builds | Compiles only what changed |
| Signing | With an Apple Development certificate, or ad-hoc |
| Devices | An app that was built and signed on Linux runs on an iPhone |
| Simulator | Builds for it on a Mac |
| Tests | Runs unit tests in the simulator |
| Archives | Writes an `.xcarchive` and an `.ipa` file |

What does not work is in [Known limitations](limitations.md).
