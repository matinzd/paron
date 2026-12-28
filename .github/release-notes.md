Paron is a cross-platform, Xcode-compatible build tool. Bring your Xcode project and build your iOS app with one command.

**This is an early version, for trying it out.** It builds many apps, but not every app. It is not ready for the work that you depend on.

## What is new

An app that stopped or looked wrong with 0.1.0-alpha.4 may build now. These changes are for Linux. On a Mac, Xcode already does all of this.

As a test, 74 app targets of 12 open source projects were built for the simulator. 72 of them build now. On 25 December 2026, it was 52 ([more about this count](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md#apps-of-other-people)).

**Start archived apps on iOS 27**

- An app that was archived on Linux could stop at its start on iOS 27, with `mis-aligned LINKEDIT string pool`. This is fixed ([#300](https://github.com/matinzd/paron/pull/300)). If you made an archive with an older version, make it again.

**Use Core Data**

- Core Data models compile, with all their versions and the Swift or Objective-C classes that Xcode makes for them ([#292](https://github.com/matinzd/paron/pull/292)). Models with conditions, such as fetch request templates, still stop the build.

**Run the scripts of a scheme**

- The scripts that a scheme has before and after a build or an archive run now ([#294](https://github.com/matinzd/paron/pull/294), [#298](https://github.com/matinzd/paron/pull/298)). [NetNewsWire](https://github.com/Ranchero-Software/NetNewsWire) makes a source file this way, and it builds now.

**Use more of asset catalogues**

- Custom symbols ([#268](https://github.com/matinzd/paron/pull/268)), data sets ([#269](https://github.com/matinzd/paron/pull/269)) and sprite atlases ([#272](https://github.com/matinzd/paron/pull/272)) compile.
- The home screen shows the dark and the tinted icon of an app ([#275](https://github.com/matinzd/paron/pull/275)). For an Icon Composer file (`.icon`), it is still the light one.
- An image, a colour or another asset with an accent in its name did not load. Now it does ([#271](https://github.com/matinzd/paron/pull/271)).

**Build games with SpriteKit**

- A folder `.atlas` compiles to a texture atlas ([#290](https://github.com/matinzd/paron/pull/290)).

**Show texts by device and by width**

- A text in a string catalogue can differ by device, such as "On My iPhone" and "On My iPad", and by the width of the screen ([#286](https://github.com/matinzd/paron/pull/286)).

**Build more storyboards and xibs**

- Controllers in a xib ([#262](https://github.com/matinzd/paron/pull/262)), the old web view `UIWebView` ([#261](https://github.com/matinzd/paron/pull/261)), and previews of segues, also called peek and pop ([#260](https://github.com/matinzd/paron/pull/260)), compile.
- An outlet or an action that leads to another scene no longer stops the build. Paron leaves it out with a warning, and Xcode does so without a message ([#249](https://github.com/matinzd/paron/pull/249)).
- Some storyboards compiled before, but not as with Xcode, and without a message. For example, an image with an empty symbol configuration was transparent, and the text of a table cell could cover a switch. These are fixed ([#263](https://github.com/matinzd/paron/pull/263), [#265](https://github.com/matinzd/paron/pull/265)). If your app has storyboards, build it again.
- Paron gives a warning for a setting that it does not know ([#267](https://github.com/matinzd/paron/pull/267)).

## Install

The [guide](https://paron.dev/docs/install/) has the command and what else your computer needs. To update from an older version, run the same command again. The downloads are for Linux on Intel, AMD and ARM processors, and for a Mac with Apple silicon. The ones for Linux have [Swift Build](https://github.com/swiftlang/swift-build) in them, so there is nothing else to get from here.

## You bring the iOS SDK

It comes with your own Xcode, and no download here has a part of it. Apple's terms do not permit using it on an ordinary Linux computer: read [what the terms say](https://paron.dev/docs/apple/) and decide for yourself if your use is allowed.

## What it cannot do yet

On a Mac, Paron calls the `xcodebuild` of Xcode, so these limits are the ones of Linux:

- Some rare parts of storyboards and xibs, for example the `ARView` of RealityKit, or a collection view controller in a xib.
- Metal shaders and Core ML models.
- Core Data models with fetch request templates or derived attributes, and mapping models.
- The layers of an Icon Composer file: the app gets a flat icon.
- App Intents: Siri, Shortcuts and Spotlight do not find them.
- String catalogues with substitutions (`%#@files@`).
- Apps for watchOS, tvOS and macOS.

This version was not tested on a real iPhone, and an upload to the App Store was not tried.

When something is not supported, the build stops and names it, or gives a warning when the app still works without it. A few exceptions have no message. The [known limitations](https://github.com/matinzd/paron/blob/master/docs/LIMITATIONS.md) name them and everything else.

Did an app not build? Please [open an issue](https://github.com/matinzd/paron/issues) with the message that you got.

Paron is an independent project and has not been authorized, sponsored, or otherwise approved by Apple Inc.
