Paron is a cross-platform, Xcode-compatible build tool. Bring your Xcode project and build your iOS app with one command.

**This is an early version, for trying it out.** It builds many apps, but not every app. It is not ready for the work that you depend on.

## What is new

An app that stopped or looked wrong with 0.1.0-alpha.2 may build now. These changes are for Linux. On a Mac, Xcode already does all of this.

**Build apps with CocoaPods**

- The scripts of `pod install` run without a change to your system or to the files of the pods, with `use_frameworks!` and with static pods ([#188](https://github.com/matinzd/paron/pull/188)). They need three programs that Ubuntu does not always have: `sudo apt install bsdextrautils file rsync`.
- As a test, [SwiftHub](https://github.com/khoren93/SwiftHub), an app with 60 pods, was built. SwiftLint and the code generator of Apollo are programs for a Mac, so empty scripts took their place. The app was not started.

**Use more kinds of images and icons**

- PDF and SVG images in an asset catalogue work, also with "Preserve Vector Data" ([#178](https://github.com/matinzd/paron/pull/178)). Text in an SVG is left out, with a warning. Turn it into outlines first.
- An app with an Icon Composer file (`.icon`) has an icon. It is a flat picture: the glass, the shadows, and the dark and tinted variants are left out, with a warning ([#182](https://github.com/matinzd/paron/pull/182)).

**Use the Swift names of your resources**

- `Image(.photo)`, `Color(.brand)` and `Text(.welcome)` compile, with the same names as in Xcode ([#175](https://github.com/matinzd/paron/pull/175)).

**Show the right plurals**

- Texts with a plural in a string catalogue, such as "1 file" and "3 files", were wrong in every app. Now they are right ([#177](https://github.com/matinzd/paron/pull/177)). If your app has plurals, build it again.

**Wait less for a clean build**

- In a terminal, each clean build compiled parts of the iOS SDK again. For a small app, it took 35 to 55 seconds, and now it takes about 3 ([#187](https://github.com/matinzd/paron/pull/187)). The first build on a computer still takes longer.

## Install

The [guide](https://paron.dev/docs/install/) has the command and what else your computer needs. To update from an older version, run the same command again. The downloads are for Linux on Intel, AMD and ARM processors, and for a Mac with Apple silicon. The ones for Linux have [Swift Build](https://github.com/swiftlang/swift-build) in them, so there is nothing else to get from here.

## You bring the iOS SDK

It comes with your own Xcode, and no download here has a part of it. Apple's terms do not permit using it on an ordinary Linux computer: read [what the terms say](https://paron.dev/docs/apple/) and decide for yourself if your use is allowed.

## What it cannot do yet

On a Mac, Paron calls the `xcodebuild` of Xcode, so these limits are the ones of Linux:

- Storyboards and xibs with some elements, for example collection views, segmented controls, date pickers, bar button items and gesture recognizers.
- Metal shaders, Core Data models and Core ML models.
- Symbols, and dark and tinted app icons in asset catalogues.
- String catalogues with substitutions (`%#@files@`).
- Apps for watchOS, tvOS and macOS.

This version was not tested on a real iPhone, and an upload to the App Store was not tried.

When something is not supported, the build stops and names it, or gives a warning when the app still works without it. A few exceptions have no message. The [known limitations](https://github.com/matinzd/paron/blob/master/docs/LIMITATIONS.md) name them and everything else.

Did an app not build? Please [open an issue](https://github.com/matinzd/paron/issues) with the message that you got.

Paron is an independent project and has not been authorized, sponsored, or otherwise approved by Apple Inc.
