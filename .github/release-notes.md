Paron is a cross-platform, Xcode-compatible build tool. Bring your Xcode project and build your iOS app with one command.

**This is an early version, for trying it out.** It builds many apps, but not every app. It is not ready for the work that you depend on.

## What is new

Most of these changes are for Linux. On a Mac, Xcode already does this. The one for tests is for a Mac.

**Find your app in Shortcuts and Spotlight**

- An app that is built on Linux now has a description of its App Intents, so Shortcuts finds and runs them ([#311](https://github.com/matinzd/paron/pull/311)). Siri reads the same description, but no release was tried with Siri yet. Enums and summaries ([#312](https://github.com/matinzd/paron/pull/312)), entities and their queries ([#315](https://github.com/matinzd/paron/pull/315)) work too.
- Widgets and controls have their settings ([#318](https://github.com/matinzd/paron/pull/318)).
- App Shortcuts are in Shortcuts and Spotlight without any setup, also with translated phrases ([#320](https://github.com/matinzd/paron/pull/320)). Siri only gets the exact phrases, and not the model that Xcode makes for ones that are nearly the same.
- Intents in a framework or a Swift package are found ([#321](https://github.com/matinzd/paron/pull/321)).
- The macros `@ComputedProperty`, `@DeferredProperty` and `@UnionValue` work ([#322](https://github.com/matinzd/paron/pull/322)), and so do Apple's schemas, such as `@AppIntent(schema: .system.open)` ([#330](https://github.com/matinzd/paron/pull/330)).
- An intent can have a file, a person, a place, an amount of money or a duration as a value ([#332](https://github.com/matinzd/paron/pull/332)).

**Get an app ready for the App Store**

These changes add what the App Store and TestFlight ask for. An upload was not tried yet.

- An app with one large icon also gets the small icon files for the home screen ([#334](https://github.com/matinzd/paron/pull/334)). A picture that does not have the size that its icon set says is left out with a warning, and the build stops when no other one is left. Xcode does the same.
- The `Info.plist` names the Xcode that your iOS SDK comes from ([#335](https://github.com/matinzd/paron/pull/335)). If you prepared the SDK with an older version of Paron, prepare it again.
- A signed app keeps the entitlement that TestFlight needs ([#338](https://github.com/matinzd/paron/pull/338)).
- There is a warning when the certificate of Apple is missing next to yours ([#339](https://github.com/matinzd/paron/pull/339)).

**Trust the result of your tests**

- `paron test` could say that the tests passed although the test program crashed, or although a test of Swift Testing failed. Now such a run fails ([#329](https://github.com/matinzd/paron/pull/329)).

**Other corrections**

- An app did not find a file such as `Café.txt`. Now the names of the files are as with Xcode ([#331](https://github.com/matinzd/paron/pull/331)).
- In a Core Data model, an entity that inherits a relationship could have another version hash than with Xcode ([#319](https://github.com/matinzd/paron/pull/319)).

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
- App Intents with a measurement as a value, such as a length, and a few rare kinds. A warning names each one that is left out. A type with one of Apple's schemas is not checked against it.
- Push notifications in an app for the App Store: write `production` for `aps-environment` in your entitlements file, because Paron does not take it from the profile, and gives no message.
- String catalogues with substitutions (`%#@files@`).
- Apps for watchOS, tvOS and macOS.

This version was not tested on a real iPhone, and an upload to the App Store was not tried.

When something is not supported, the build stops and names it, or gives a warning when the app still works without it. A few exceptions have no message. The [known limitations](https://github.com/matinzd/paron/blob/master/docs/LIMITATIONS.md) name them and everything else.

Did an app not build? Please [open an issue](https://github.com/matinzd/paron/issues) with the message that you got.

Paron is an independent project and has not been authorized, sponsored, or otherwise approved by Apple Inc.
