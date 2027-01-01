Paron is a cross-platform, Xcode-compatible build tool. Bring your Xcode project and build your iOS app with one command.

**This is an early version, for trying it out.** It builds many apps, but not every app. It is not ready for the work that you depend on.

## What is new

Many more apps build on Linux. As a test, 40 apps were built there on 31 December 2026, nearly all of them open source apps of other people, and 33 of them build ([the list, and why seven do not](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md#the-apps-of-real-apps)). Nearly all changes are for Linux. On a Mac, Xcode already does this.

**Build apps of React Native and Expo**

- A new React Native app installs its pods and builds ([#355](https://github.com/matinzd/paron/pull/355)), with [the steps for React Native](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md#react-native). An app of Expo builds too, with [a few more steps](https://github.com/matinzd/paron/blob/master/docs/SWIFT_BUILD.md#expo).
- Swift code can use C++ directly ([#356](https://github.com/matinzd/paron/pull/356)), and C++ code works together with libraries that Xcode compiled ([#388](https://github.com/matinzd/paron/pull/388)).
- Scripts of a project run in `bash`, as on a Mac ([#371](https://github.com/matinzd/paron/pull/371)). They can call more programs that only a Mac has: `xcrun` with an SDK ([#350](https://github.com/matinzd/paron/pull/350), [#352](https://github.com/matinzd/paron/pull/352), [#367](https://github.com/matinzd/paron/pull/367)), `lipo -remove` ([#350](https://github.com/matinzd/paron/pull/350)), `xcodebuild -version` and `-create-xcframework` ([#355](https://github.com/matinzd/paron/pull/355)), `PlistBuddy` ([#383](https://github.com/matinzd/paron/pull/383)) and `genstrings` ([#386](https://github.com/matinzd/paron/pull/386)).

**Use more Swift packages**

- Macros that a package brings are built and used ([#365](https://github.com/matinzd/paron/pull/365)).
- A plug-in that a package uses for itself can run a program that the package builds ([#467](https://github.com/matinzd/paron/pull/467)). One that a target of your project uses still does not run, with a warning.
- A manifest gets the same answers as on a Mac, so a package does not choose its parts for Linux by mistake ([#366](https://github.com/matinzd/paron/pull/366)).
- A Swift package without a project builds from its folder ([#370](https://github.com/matinzd/paron/pull/370)).

**Use more kinds of files**

- Intent definitions (`.intentdefinition`) from before App Intents, with classes in Swift ([#357](https://github.com/matinzd/paron/pull/357)).
- Most mapping models of Core Data ([#399](https://github.com/matinzd/paron/pull/399)). One with a condition in an expression, for example, still stops the build, which names the part.
- Sticker packs for Messages ([#358](https://github.com/matinzd/paron/pull/358)). Prepare your iOS SDK again for these, because Paron takes one more file from your Xcode.
- Icons that an app can change to ([#368](https://github.com/matinzd/paron/pull/368)), images for right-to-left languages ([#390](https://github.com/matinzd/paron/pull/390)) and launch images ([#459](https://github.com/matinzd/paron/pull/459)).
- Plurals by name in string catalogues, such as `%#@files@` ([#361](https://github.com/matinzd/paron/pull/361)).
- The translations of storyboards and xibs ([#369](https://github.com/matinzd/paron/pull/369)). Their own fonts show without an entry in the `Info.plist` ([#451](https://github.com/matinzd/paron/pull/451)).
- Extensions of ExtensionKit ([#385](https://github.com/matinzd/paron/pull/385)) and App Clips ([#380](https://github.com/matinzd/paron/pull/380)).

**Do more with App Intents**

- Intents with a measurement, such as a length or a speed, are in Shortcuts ([#342](https://github.com/matinzd/paron/pull/342)).
- A type with one of Apple's schemas is checked against it, and the build stops with the errors of Xcode ([#344](https://github.com/matinzd/paron/pull/344), [#346](https://github.com/matinzd/paron/pull/346), [#348](https://github.com/matinzd/paron/pull/348)).

**Sign and upload an app**

- An example app that was archived on Linux went through App Store Connect and TestFlight to an iPhone, and works there ([#359](https://github.com/matinzd/paron/pull/359)). See [what was tested](https://github.com/matinzd/paron/blob/master/docs/ARCHIVE.md#upload-to-app-store-connect).
- Other users of the computer could see the password of your certificate when Paron called `openssl`. Now they cannot ([#452](https://github.com/matinzd/paron/pull/452)). Give the password in `PARON_IDENTITY`, because they can still see one that you write after `--identity`.
- A wrong password or a missing signing file stops the build at its start, and not at its end ([#351](https://github.com/matinzd/paron/pull/351), [#452](https://github.com/matinzd/paron/pull/452)).

**Apps that built, but did not work as with Xcode**

- An app for an iOS before 26 that uses `Span` stopped at its start ([#402](https://github.com/matinzd/paron/pull/402)). Apps for iOS 15 and 16 now get the Swift libraries that these systems do not have ([#447](https://github.com/matinzd/paron/pull/447)).
- A picture in Display P3 was missing in SwiftUI ([#403](https://github.com/matinzd/paron/pull/403)).

**On a Mac**

- Paron takes the SDK of the Xcode that you chose with `xcode-select` or `DEVELOPER_DIR` ([#481](https://github.com/matinzd/paron/pull/481)).

There are many smaller corrections, for example for static libraries that define the same symbol twice ([#460](https://github.com/matinzd/paron/pull/460), [#471](https://github.com/matinzd/paron/pull/471)), and for files whose names have other upper and lower case letters than the code ([#387](https://github.com/matinzd/paron/pull/387), [#393](https://github.com/matinzd/paron/pull/393), [#398](https://github.com/matinzd/paron/pull/398), [#463](https://github.com/matinzd/paron/pull/463)). [All changes since 0.1.0-alpha.6](https://github.com/matinzd/paron/compare/v0.1.0-alpha.6...v0.1.0-alpha.7) are on GitHub.

## Install

The [guide](https://paron.dev/docs/install/) has the command and what else your computer needs. To update from an older version, run the same command again. The downloads are for Linux on Intel, AMD and ARM processors, and for a Mac with Apple silicon. The ones for Linux have [Swift Build](https://github.com/swiftlang/swift-build) in them, so there is nothing else to get from here.

## You bring the iOS SDK

It comes with your own Xcode, and no download here has a part of it. Apple's terms do not permit using it on an ordinary Linux computer: read [what the terms say](https://paron.dev/docs/apple/) and decide for yourself if your use is allowed.

## What it cannot do yet

On a Mac, Paron calls the `xcodebuild` of Xcode, so these limits are the ones of Linux:

- Some rare parts of storyboards and xibs, for example the `ARView` of RealityKit, or a collection view controller in a xib.
- Metal shaders and Core ML models.
- Core Data models with fetch request templates or derived attributes, and mapping models with some expressions.
- The layers of an Icon Composer file: the app gets a flat icon.
- A few rare kinds of App Intents. A warning names each one that is left out.
- Some macros of Apple, such as `@Generable` of FoundationModels and the ones of TipKit.
- Plug-ins of Swift packages that a target of your project uses, such as the one of SwiftLint: they do not run, with a warning.
- Scripts that call a program for a Mac, such as the `swiftlint` or the SwiftGen of a pod, or `/usr/bin/sips`: they stop the build.
- Push notifications in an app for the App Store: write `production` for `aps-environment` in your entitlements file, because Paron does not take it from the profile, and gives no message.
- Substitutions of a string catalogue that vary by device or by width.
- Apps for watchOS, tvOS and macOS.

Only small example apps from Linux were tried on a real iPhone, and one of them with TestFlight. The review of the App Store was not tried, and the screens of the 33 apps were not all compared with the ones of Xcode.

When something is not supported, the build stops and names it, or gives a warning when the app still works without it. A few exceptions have no message. The [known limitations](https://github.com/matinzd/paron/blob/master/docs/LIMITATIONS.md) name them and everything else.

Did an app not build? Please [open an issue](https://github.com/matinzd/paron/issues) with the message that you got.

Paron is an independent project and has not been authorized, sponsored, or otherwise approved by Apple Inc.
