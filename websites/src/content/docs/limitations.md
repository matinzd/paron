---
title: Known limitations
description: What Paron cannot do yet, and what happens when your project needs it.
order: 100
group: Reference
contents: true
---

When something is not supported, the build **stops** and names it. It prints a **warning** when the app still works without it. The few cases that give **no message** are marked.

This page is about Linux, and has the limits that most projects can meet. On a Mac, Paron calls the `xcodebuild` of your Xcode, which has none of them, apart from [tests](simulator.md#run-unit-tests). The [full list](https://github.com/matinzd/paron/blob/master/docs/LIMITATIONS.md) is in the repository.

## Projects

| What | What happens |
| --- | --- |
| Watch apps | Warning. The app does not have them |
| Apps for macOS, watchOS, tvOS and Mac Catalyst, and command line tools | Not supported |
| Plug-ins of Swift packages | Warning. They do not run |
| Scripts of a scheme, before and after the build | Warning. They do not run |
| A deployment target before iOS 15 | Stops, as in Xcode 27 |

The scripts of CocoaPods need three programs that Ubuntu does not always have: `sudo apt install bsdextrautils file rsync`. Without one of them, the build stops and names it. A script of your own that calls a program of a Mac by its full path, such as `/usr/libexec/PlistBuddy`, stops the build. So does one that calls a program for a Mac in the project, such as the `swiftlint` of a pod: Paron names the program and says what to do.

`pod install` on Linux can leave the folder of a pod empty without an error, for example the one of `FirebaseAnalytics`. Paron stops before the build, names the pods and shows the commands that download them again.

Of `-destination`, only the platform is used, and only with `-scheme`. A warning names the rest.

## Files that need a compiler of Apple

| What | What happens |
| --- | --- |
| Metal, Core Data and Core ML files | Stops |
| Intent definitions and texture atlases | Stops |
| A string catalogue with substitutions | Stops |
| Icon Composer files (`.icon`) | Warning. The app icon is a flat picture, without the glass |
| A launch screen with a part that Paron does not know | Warning. The launch screen is empty |

## Code

- **App Intents** give a warning. Siri, Shortcuts and Spotlight do not find them.
- **Upper and lower case count.** `#import "view.h"` does not find `View.h`.
- **Some macros are missing.** [Swift on Linux](swift.md#the-macros) has the list.

## Build settings

Swift Build applies the settings as Xcode does. Sanitizers, code coverage, profiles, link-time optimization of C, merged libraries, typed allocators and pointer authentication are not possible. Each gives a warning with its name.

## Storyboards and xibs

This part is experimental. These stop the build:

- A controller or a menu at the top of a xib.
- The `ARView` of RealityKit, and the old web view (`UIWebView`).

A custom font in attributed text keeps its name, with **no message**. Xcode writes the system font there when the Mac does not have the font.

If your storyboard does not compile, [compile it once on a Mac](assets.md#or-compile-them-once-on-a-mac).

## Asset catalogues

This part is experimental. Paron leaves these out, with a warning for each:

- Symbols, data sets and sprite atlases.
- Dark and tinted app icons.
- Images with slicing, and images for a size class, a display gamut or a language.
- Text in a PDF image, when its font is not in the file.
- Characters in the text of an SVG image that are not in Western European languages.

The result was checked in the simulator of iOS 27.2, not on a device.

## Signing and the App Store

- Uploading to the App Store is not tested.
- On-demand resources are in the app itself, with a warning.
- There is no command to install an app. [Run on a device](device.md#install-and-start) shows what to use.
