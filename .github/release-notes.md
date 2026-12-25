Paron is a cross-platform, Xcode-compatible build tool. Bring your Xcode project and build your iOS app with one command.

**This is an early version, for trying it out.** It builds many apps, but not every app. It is not ready for the work that you depend on.

## Install

The [guide](https://paron.dev/docs/install/) has the command and what else your computer needs. The downloads are for Linux on Intel, AMD and ARM processors, and for a Mac with Apple silicon. The ones for Linux have [Swift Build](https://github.com/swiftlang/swift-build) in them, so there is nothing else to get from here.

## You bring the iOS SDK

It comes with your own Xcode, and no download here has a part of it. Apple's terms do not permit using it on an ordinary Linux computer: read [what the terms say](https://paron.dev/docs/apple/) and decide for yourself if your use is allowed.

## What it cannot do yet

On a Mac, Paron calls the `xcodebuild` of Xcode, so these limits are the ones of Linux:

- Storyboards and xibs with some elements, for example collection views, segmented controls, date pickers and gesture recognizers.
- Metal shaders, Core Data models and Core ML models.
- PDF and SVG images, symbols and dark app icons in asset catalogues.
- Names of resources in code, such as `Image(.photo)`.
- Apps for watchOS, tvOS and macOS.
- An upload to the App Store is not tested.

When something is not supported, the build stops and names it, or gives a warning when the app still works without it. A few exceptions have no message. The [known limitations](https://github.com/matinzd/paron/blob/master/docs/LIMITATIONS.md) name them and everything else.

Did an app not build? Please [open an issue](https://github.com/matinzd/paron/issues) with the message that you got.

Paron is an independent project and has not been authorized, sponsored, or otherwise approved by Apple Inc.
