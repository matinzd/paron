Paron is a cross-platform, Xcode-compatible build tool. Bring your Xcode project and build your iOS app with one command.

**This is an early version, for trying it out.** It builds many apps, but not every app. It is not ready for the work that you depend on.

## What is new

An app that stopped or looked wrong with 0.1.0-alpha.3 may build now. Except for `paron check`, these changes are for Linux. On a Mac, Xcode already does all of this.

**See the problems of a project before you build**

- `paron check` lists what Paron does not support in your project, all at once. It takes the options of `paron xcodebuild`, needs no iOS SDK and changes no file ([#229](https://github.com/matinzd/paron/pull/229)).

**Build more storyboards and xibs**

- 68 of the 71 elements of Interface Builder compile now, up from 24. New are, for example, collection views, bar buttons and toolbars, gesture recognizers, segmented controls, date pickers, map and web views, split views and popovers ([#205](https://github.com/matinzd/paron/pull/205), [#210](https://github.com/matinzd/paron/pull/210) to [#215](https://github.com/matinzd/paron/pull/215)).
- Size classes work ([#209](https://github.com/matinzd/paron/pull/209)), and so do the layout guides of storyboards from before iOS 11 ([#202](https://github.com/matinzd/paron/pull/202)).
- A table or a collection view can be inside a cell ([#237](https://github.com/matinzd/paron/pull/237)).
- Some storyboards compiled before, but with other colours, fonts or margins than with Xcode, and without a message. These are fixed ([#201](https://github.com/matinzd/paron/pull/201), [#217](https://github.com/matinzd/paron/pull/217), [#220](https://github.com/matinzd/paron/pull/220)). If your app has storyboards, build it again.

**Open projects in the new format of Xcode 27**

- Paron reads a `project.xcproj` that Xcode 27.2 wrote. Before, it could not read any real one ([#235](https://github.com/matinzd/paron/pull/235)).
- The command `paron project convert` is gone, because Xcode could not open what it wrote. On a Mac, `xcodebuild -convert-project` converts a project.

**Use Swift packages with compiled frameworks**

- An app with a binary target (XCFramework), such as Lottie, also builds for a device ([#226](https://github.com/matinzd/paron/pull/226)). For a zip, Swift needs one more program: `sudo apt install unzip`.

**Get a clear error from pods**

- `pod install` on Linux can leave the folder of a pod empty. Paron stops before the build and shows the commands that download the pod again ([#223](https://github.com/matinzd/paron/pull/223)).
- When a script calls a program that only runs on a Mac, such as SwiftLint, Paron names the program and says what to do ([#206](https://github.com/matinzd/paron/pull/206)).

**Keep the text of SVG images**

- Text in an SVG is drawn, with free fonts that have the widths of Helvetica, Times and Courier. A warning names another font or a missing character ([#200](https://github.com/matinzd/paron/pull/200)).

## Install

The [guide](https://paron.dev/docs/install/) has the command and what else your computer needs. To update from an older version, run the same command again. The downloads are for Linux on Intel, AMD and ARM processors, and for a Mac with Apple silicon. The ones for Linux have [Swift Build](https://github.com/swiftlang/swift-build) in them, so there is nothing else to get from here.

## You bring the iOS SDK

It comes with your own Xcode, and no download here has a part of it. Apple's terms do not permit using it on an ordinary Linux computer: read [what the terms say](https://paron.dev/docs/apple/) and decide for yourself if your use is allowed.

## What it cannot do yet

On a Mac, Paron calls the `xcodebuild` of Xcode, so these limits are the ones of Linux:

- Some rare parts of storyboards and xibs, for example the `ARView` of RealityKit, the old web view (`UIWebView`), or a controller in a xib.
- Metal shaders and Core ML models.
- Core Data models with fetch request templates or derived attributes, and mapping models.
- Symbols, and dark and tinted app icons in asset catalogues.
- String catalogues with substitutions (`%#@files@`).
- Apps for watchOS, tvOS and macOS.

This version was not tested on a real iPhone, and an upload to the App Store was not tried.

When something is not supported, the build stops and names it, or gives a warning when the app still works without it. A few exceptions have no message. The [known limitations](https://github.com/matinzd/paron/blob/master/docs/LIMITATIONS.md) name them and everything else.

Did an app not build? Please [open an issue](https://github.com/matinzd/paron/issues) with the message that you got.

Paron is an independent project and has not been authorized, sponsored, or otherwise approved by Apple Inc.
