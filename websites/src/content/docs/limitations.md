---
title: Known limitations
description: What Paron cannot do yet, and what happens when your project needs it.
order: 100
group: Reference
contents: true
---

When something is not supported, the build **stops** and names it. It prints a **warning** when the app still works without it. The few cases that give **no message** are marked.

This page has the limits that most projects can meet. The [full list](https://github.com/matinzd/paron/blob/master/docs/LIMITATIONS.md) is in the repository.

## Projects

On Linux, Paron builds iOS apps with Swift Build, the engine inside Xcode. On a Mac it builds with its own older engine, which can do less.

| What | On Linux | On a Mac |
| --- | --- | --- |
| Workspaces | Work | Stops |
| Projects with CocoaPods | Tried with one app: its pods build | Stops |
| App extensions and widgets | Work | Warning. The app does not have them |
| Watch apps | Warning. The app does not have them | Warning. The app does not have them |
| Apps for watchOS, tvOS and Mac Catalyst | Not supported | Not supported |
| A library or framework of another project | Works | Stops |
| Swift packages with dependencies or resources | Work | Stops |
| Plug-ins of Swift packages | Warning. They do not run | Warning. They do not run |
| A deployment target before iOS 15 | Stops, as in Xcode 27 | Builds |

Of `-destination`, only the platform is used, and only with `-scheme`. A warning names the rest.

## Files that need a compiler of Apple

| What | What happens |
| --- | --- |
| Metal, Core Data and Core ML files | Stops |
| Intent definitions and texture atlases | Stops |
| A string catalogue with substitutions | Stops |
| Icon Composer files (`.icon`) | Warning. The app has a blank icon |
| The launch screen, from a storyboard or xib | Warning. The launch screen is empty |

## Code

- **Names of resources in code**, such as `Image(.photo)` and `Text(.welcome)`, stop the compiler. Xcode writes code for them, and Paron does not. Use `Image("photo")`.
- **App Intents** give a warning. Siri, Shortcuts and Spotlight do not find them.
- **On Linux, upper and lower case count.** `#import "view.h"` does not find `View.h`.
- **On Linux, some macros are missing.** [Swift on Linux](swift.md#the-macros) has the list.

## Build settings

Sanitizers, code coverage, profiles and link-time optimization are not applied. Each gives a warning with its name, and so does any other setting that would change the app. [Coverage](coverage.md) has the numbers.

## Storyboards and xibs

This part is experimental. These stop the build:

- Segmented controls, collection views, date pickers, map views and web views.
- Gesture recognizers, bar button items and refresh controls.
- Size classes and the keyboard layout guide.
- Popover segues, and a xib with more than one object at its top.

A custom font gets a slightly different description than Xcode writes, with **no message**.

If your storyboard does not compile, [compile it once on a Mac](assets.md#or-compile-them-once-on-a-mac).

## Asset catalogues

This part is experimental. Paron leaves these out, with a warning for each:

- Symbols, data sets and sprite atlases.
- Dark and tinted app icons.
- Images with slicing, and images for a size class, a display gamut or a language.
- PDF and SVG images. They are copied as files, and the app does not find them by name.

The result was checked in the simulator of iOS 27.2, not on a device.

## Signing and the App Store

- Uploading to the App Store is not tested.
- There is no `.dSYM` file, so crash reports are harder to read.
- On-demand resources are in the app itself, with a warning.
- There is no command to install an app. [Run on a device](device.md#install-and-start) shows what to use.
