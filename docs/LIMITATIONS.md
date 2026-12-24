# Known limitations

What `paron` cannot do yet. When something is not supported, the build stops and names it. It
prints a warning when the app still works without it. The exceptions are marked **no
message**. What is planned is in [`PLAN.md`](PLAN.md), and
[`COVERAGE.md`](COVERAGE.md) lists every feature by name.

A project with a storyboard or a xib, or with an asset catalogue, also gets one line that says that
support for it is experimental. The line stays until that area is complete. It does not stop the
build, and does not show for files that were compiled on a Mac.

On Linux, [Swift Build](SWIFT_BUILD.md) builds iOS apps, and it has
[limits of its own](SWIFT_BUILD.md#what-does-not-work). The sections [Parts of a
project](#parts-of-a-project) and [Projects and toolchain](#projects-and-toolchain) are about the old
engine, which `--engine paron` chooses and which builds on a Mac.

## Storyboards and xibs

These stop the build. A `.storyboardc` or `.nib` compiled on a Mac and placed beside the
source is used in its place ([`ASSETS.md`](ASSETS.md)).

* **In the menu of a button:** the image or the shortcut of a command, which stop `ibtool` too,
  alternates, system menus and a class of the app. The menu of anything but a button.
* **A button style other than plain, gray, tinted and filled.** `ibtool` of Xcode 27.2
  does not know another one either: it drops the style without a message.
* **Popover segues, and a segue from anything but a control, a table view cell or a container
  view.**
* **Size class variations, the keyboard layout guide and `lastBaseline`.**
* **Any view but a plain view, a label, an image view, a scroll view, a stack view, a table view,
  a container view, a text view, a search bar, a progress view, an activity indicator and these
  controls:** a button, a text field, a switch, a slider, a stepper, a page control and a control of
  the app. For example a segmented control, a collection view or a date picker.
* **A view inside a control or a text view.** `ibtool` ends without a message.
* **A xib with more than one object at its top.**
* **In attributed text:** a font of macOS that iOS does not have, such as `titleBar`.
* **In a table view or a scroll view:** a refresh control. `ibtool` drops it without a message.
* **In a table view:** a cell's background view or selected background view.
* **Controllers other than a view controller, a table view controller, a navigation controller
  and a tab bar controller**, a navigation controller inside another, a controller that two
  others hold, the style of a navigation bar, bars that hide themselves, the appearance
  settings of a tab bar or its items, bar button items and gesture recognizers.

These give a warning. `ibtool` drops the same things without a message:

* **In a menu:** every action of a command but the last. In a xib, all of them: UIKit does not
  connect the actions of a command there, also in an app built with Xcode.
* **In attributed text:** links, tab stops, lists, a writing direction, and every attribute that
  is not in [`STORYBOARDS.md`](STORYBOARDS.md#attributed-text). A label keeps only its first
  paragraph style.
* **The multiplier of a constraint that is zero, negative or not a number.** It counts as 1.
* **In a button configuration of a document in `Base.lproj`:** the fonts, the colours and the rest
  of the look of an attributed title or subtitle
  ([`STORYBOARDS.md`](STORYBOARDS.md#attributed-text)).
* **A text field or a text view that takes attributed text and has none** loses its font, its
  colour and its plain text. In a storyboard of Xcode 5 or later, it needs `usesAttributedText`.
* **A deployment target before 15.0**, which Xcode 27.2 does not support either. Storyboards and
  xibs are compiled for iOS 15 and later, so on an older system a screen can look wrong or fail
  to load. `ibtool` writes more for such a target.

This compiles, but not as with Xcode, with **no message**:

* **A custom font** gets other options in its font descriptor than `ibtool` writes.
* **Attributed text of a label with more than one part**, and rarely of a text field, can have its
  shadow in the nib once where `ibtool` writes an equal one again. The screen is the same.
* **A controller that more than one container view shows** gets the size of the first one in the
  document. `ibtool` takes one of them, and not always the same.
* **Autoresizing masks in rare cases:** a view that shrinks to nothing at 0, 0 is 1000×1000 with
  `ibtool`, and in a view without a frame, a view with fractions can be a point larger or smaller.

### Colours

All other colours have exactly the values that `ibtool` writes
([`STORYBOARDS.md`](STORYBOARDS.md#colours)). These stop the build, and all are rare:

| Colour | Why | When it happens |
| --- | --- | --- |
| CMYK | macOS converts it with a colour profile that `paron` does not have | the colour was picked with the CMYK sliders |
| A system colour of macOS (`colorSpace="catalog"`) | `paron` builds for iOS | the element was copied from a Mac app |
| A system colour that `paron` does not know | the table is the one of Xcode 27.2 | a newer Xcode adds a colour. Add it to `system` in `crates/paron/src/ib/colour.rs` |
| A named colour that is not in the document's `<resources>` | its components are not known | the file was edited by hand |
| An sRGB, Display P3 or Adobe RGB colour with an alpha over 1, or with a component over 1 when all are steps of 1/255 | `ibtool` packs these into bytes, and a number that is too large gives an unrelated colour | the file was edited by hand |

A colour of an asset catalogue compiles. An app without an `Assets.car` shows its light mode
look in dark mode too, and the build prints a warning.

## Asset catalogues

Image sets, colour sets and the app icon compile into an `Assets.car`. The build prints a
warning for each thing it leaves out. A damaged `Contents.json` stops the build.

* **Symbols, data sets and sprite atlases.**
* **Dark and tinted app icons**, slicing and alignment insets, images for a size class, a
  display gamut or a language, and colours for a language.
* **Images and colours for Mac Catalyst.**
* **Six rare kinds of set**: `.glyphset`, `.iconbadgeset`, `.iconstack`, `.iconstackgroup`,
  `.modelset` and `.sidebariconset`.
* **A colour that `actool` guesses at**: one with a component that is not a number, or
  without a colour space that `paron` knows. `actool` gives the first white.
* **Icon Composer files** (`.icon`) are copied into the app as they are, so the app has a
  blank icon.
* **PDF and SVG images, and a PNG that is not sRGB** ship as loose files. The app finds such
  a PNG by its name. It does not find the others without their extension.
* **The file is larger than `actool`'s**, which predicts pixels before it compresses them.
* **A single 1024×1024 icon is not resized into loose files**, with a warning. The home
  screen takes it from `Assets.car`.
* **Not tested: a real device and an App Store upload.** The iOS 27.2 simulator is where the
  file was checked.

An `Assets.car` compiled on a Mac has none of these limits ([`ASSETS.md`](ASSETS.md)).

## Other files that need a compiler of Apple

* **Metal shaders, Core Data models, Core ML models, intent definitions and texture atlases**
  stop the build, which names the compiler they need. So do `lex`, `yacc`, `mig`, `iig`,
  DTrace and OpenCL sources. An app without its `default.metallib` or `.momd` would fail when it
  runs. `PARON_IGNORE_UNCOMPILED_SOURCES` and `PARON_COPY_UNCOMPILED_RESOURCES` override this
  with the old engine only.
* **The scenes in a `.scnassets` folder** are copied and not converted, with a warning. Xcode
  makes them load faster, and changes a `.dae` file into a form that iOS can read.
* **A string catalogue with substitutions** (`%#@files@`) stops the build.
* **A launch screen storyboard or xib** is not used, with a warning: the app starts with an empty
  launch screen, and still fills the whole screen. One that is compiled on a Mac is used
  ([`ASSETS.md`](ASSETS.md)). One that `paron` cannot compile is left out, with a warning that says
  why: code that loads it by name then fails.

## Parts of a project

`paron` builds an app, a command line tool, a unit test bundle, and the frameworks and the static
and dynamic libraries that they use. Another product type is refused by name. The build names what
it leaves out of a project:

| Part of the project | What happens |
| --- | --- |
| A resource bundle of the project | stops the build when the app links or contains it, because the app needs it. A warning when the app only depends on it: the app of Xcode does not have it either |
| An app extension, a watch app, an app clip or a tool | a warning, and the app does not have it |
| The app that a test bundle runs in | a warning: it is compiled for its module, and the tests run without it |
| An aggregate target or an external build system | stops the build, because it can make code or resources |
| A product of another `.xcodeproj` | stops the build when the target links or copies it. A warning when it only depends on it |
| A build rule of the project | stops the build when the target has a file for it |
| An `.xcframework` without a framework for the platform, or with a static library | stops the build |
| Public headers of a library that is not a framework, and phases for Mac such as Rez and AppleScript | a warning |
| A plug-in of a Swift package, and the `swiftSettings` and `linkerSettings` of a package | a warning |
| A file in a Swift package that is not a Swift file | a warning |
| The other targets of a scheme, and its scripts before and after the build | a warning |

## Projects and toolchain

* **Some build settings are not applied.** The settings of the compilers and of the linker give
  the arguments that Xcode gives. A setting that changes the app and that `paron` cannot apply
  prints a warning with its name: the sanitizers, code coverage, profiles, link-time optimization
  (`LLVM_LTO`, `SWIFT_LTO`), mergeable libraries, typed allocators and pointer authentication.
  The settings of the other tools do the same: more options for `actool` and `ibtool`, the
  format of property lists and `.strings` files, which files are copied, more options for
  `codesign`, and another compiler. [`COVERAGE.md`](COVERAGE.md#all-build-settings) lists them as
  **Refused**. The other settings change nothing in an app, and
  [`idle.txt`](../crates/inventory/idle.txt) says why.
* **Some build settings on the command line are not applied**, with a warning: those that say
  where files go, such as `SYMROOT` and `CONFIGURATION_BUILD_DIR` (use `-derivedDataPath`), the
  architecture, and in Swift packages the settings of the Swift compiler. One with a condition,
  such as `NAME[sdk=iphoneos*]=value`, stops the build. Xcode takes the condition as a part of
  the value.
* **Property lists and `.strings` files are copied as text.** Xcode makes them binary, and
  compresses a PNG that is not in a catalogue. iOS reads both forms.
* **The names of resources in code**, such as `Image(.photo)` and `Text(.welcome)`, need code that
  Xcode writes for a catalogue. `paron` does not write it, so the compiler stops at such a name.
* **App Intents have no `Metadata.appintents`**, with a warning: Siri, Shortcuts and Spotlight do
  not find the intents of the app.
* **On-demand resources** are in the app itself, without their tags, with a warning.
* **An embedded framework keeps its symbols.** Xcode strips them from the app in an archive.
* **A framework is for the app that contains it.** `paron` builds it for one architecture, and
  without the files that only other projects read: `.swiftinterface`, `.abi.json` and `.tbd`. A
  framework with static code has no signature until an app contains it. A framework for macOS does
  not have the folders with versions that Xcode makes there.
* **The `Info.plist` has no version of Xcode**: `DTXcode`, `DTXcodeBuild` and
  `BuildMachineOSBuild` are left out, because Linux has none. The App Store may ask for them.
* **An archive is for an app.** Xcode also makes one for a framework; `paron` stops with an error.
* **No `.dSYM` file**, and an archive keeps its symbols. Each has a warning. `SKIP_INSTALL` and
  `INSTALL_PATH` of an app do not change its archive, with a warning.
* **An app for a device has an ad-hoc signature** when no identity is given, with a warning. Xcode
  stops such a build.
* **On Linux, the case of the letters counts in code**: `#import "view.h"` does not find
  `View.h`, and neither does a search path. The files that a project names are found in any case.
* **A header is found by its path.** Xcode also finds each header of the project by its name
  alone. Here the folder must be in `HEADER_SEARCH_PATHS` or `USER_HEADER_SEARCH_PATHS`, or the
  compiler stops.
* **An XML property list with a `<![CDATA[…]]>` section**, for example an `Info.plist`, stops the
  build with `malformed XML plist`. Apple's tools read it. Write the text without the section,
  with `&lt;` and `&amp;`.
* **The SDK must be supplied**, from an Xcode installation. `paron` never ships it.
* **Swift must have the major and minor version of the SDK's compiler**, 6.4 for an Xcode 27
  SDK. Another version is refused ([`USAGE.md`](USAGE.md#the-swift-toolchain)).
* **On Linux, some macros of Apple's frameworks are missing**, and a file that uses one stops the
  build with the name of the macro: `@Generable` and the others of FoundationModels, and the
  macros of AppIntents and TipKit. The ones of SwiftUI, SwiftData, Foundation and Observation
  work ([`SWIFT.md`](SWIFT.md#the-macros)).
* **On Linux, Swift cannot use C++ directly** (`SWIFT_OBJC_INTEROP_MODE = objcxx`): the toolchain
  has no `Cxx` module for iOS. Swift can use C++ through Objective-C.
* **On Linux, a Swift app for an iOS before 12.2** stops the build. The compiler needs a file that
  only Xcode has. Xcode 27.2 itself supports iOS 15.0 and later.
* **On Linux, a Swift app for iOS 15.0 to 15.3** needs a library that `paron sdk prepare` copies
  from Xcode. Without it, the build stops and says so.
* **A Swift package that depends on other packages or declares resources** is refused.
* **iOS only.** watchOS and tvOS are not supported.
* **No install command.** Use `devicectl` on a Mac or `ideviceinstaller` on Linux
  ([`DEVICE.md`](DEVICE.md#installing)).
