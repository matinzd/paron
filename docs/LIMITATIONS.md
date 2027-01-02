# Known limitations

What Paron cannot do yet, and what happens when your project needs it.

When something is not supported, the build stops and names it. It
prints a warning when the app still works without it. The exceptions are marked **no
message**. What is planned is in the [plan](PLAN.md), and
[Coverage](COVERAGE.md) lists every feature by name.

A project with a storyboard or a xib, or with an asset catalogue, also gets one line that says that
support for it is experimental. The line stays until that area is complete. It does not stop the
build.

`paron check` lists what your project has of this, without a build
([more](BUILD.md#check-a-project-first)).

This is about Linux. On a Mac, `paron xcodebuild` calls the `xcodebuild` of Xcode, which has none of
these limits. The ones of [Swift Build](SWIFT_BUILD.md#what-does-not-work) on Linux are in its own
document.

## Storyboards and xibs

These stop the build. A `.storyboardc` or `.nib` compiled on a Mac and placed beside the
source is used in its place ([more](ASSETS.md)).

* **In the menu of a button:** the image or the shortcut of a command, which stop `ibtool` too,
  alternates, system menus and a class of the app. The menu of anything but a button.
* **A button style other than plain, gray, tinted and filled.** `ibtool` of Xcode 27.2
  does not know another one either: it drops the style without a message.
* **A segue from anything but a control, a button in a bar, a gesture recognizer, a cell or a
  container view.** Also a segue of kind `popover`, which `ibtool` compiles to one that pushes, and
  a popover that has nothing to point at, which stops `ibtool` too. The views that still get
  touches beside a popover are not in a nib: they give a warning.
* **Two segues with a preview (peek and pop) on one view**, such as the selection and the accessory of
  a cell. `ibtool` keeps only one of the previews.
* **A variation for a device other than the Mac**, such as `userInterfaceIdiom=pad`. `ibtool`
  writes a change that has no condition.
* **A xib in the format of Xcode 4** (`<archive>`). Save it again with Xcode.
* **For a size class:** the priority or the multiplier of a constraint, the image or the title of
  a button for a state, an image in an `<imageReference>`, the transparency of a view, and the
  highlighted colour of a label. With the last one, an app built with Xcode stops when it loads
  the view.
* **Any view but a plain view, a label, an image view, a scroll view, a stack view, a table view, a
  collection view, a container view, a text view, a search bar, a navigation bar, a toolbar, a tab
  bar, a progress view, an activity indicator, an effect view, a web view (`WKWebView` or
  `UIWebView`), a map view, a view of SceneKit, SpriteKit, ARKit, MetalKit or GLKit, and these
  controls:** a button, a text field, a switch, a slider, a stepper, a page control, a segmented
  control, a date picker, a picker, a colour well, a paste control, a refresh control and a control
  of the app.
* **A view inside a control or a text view.** `ibtool` ends without a message.
* **A constraint with `symbolic="NO"` and no `symbolType`**, which Xcode does not write. `ibtool` takes it
  as a constraint without standard spacing.
* **A menu at the top of a xib.** Also the accessibility settings of an object that is no view:
  `ibtool` drops them without a message.
* **In a xib, a controller that holds other controllers or cells, and a collection view controller.**
  Also a refresh control, and a constraint to an old layout guide (`topLayoutGuide`). `ibtool` loses
  some of these without a message. Use a storyboard.
* **A scene with two controllers**, which stops `ibtool` too.
* **An outlet to the first responder.** `ibtool` drops it without a message. An action to it works.
* **A constraint for `lastBaseline`.** The attribute has the name `baseline` in Interface Builder.
  `ibtool` writes a constraint without an attribute for a name that it does not know.
* **A document for tvOS, macOS or watchOS.** `ibtool` refuses it for an iOS app too.
* **In attributed text:** a font of macOS that iOS does not have, such as `titleBar`, and the
  rounded and the serif system font, which stop `ibtool` too.
* **In a table view or a scroll view:** a refresh control. `ibtool` drops it without a message. The
  one of a table view controller works.
* **In a segmented control or a date picker:** a segment without a title, which stops `ibtool` too, a
  mode or a style that `ibtool` does not know, such as `yearAndMonth`, and a date picker that does
  not use the current date and has no date. `ibtool` gives that one the time of the build.
* **In a cell with a content configuration:** an outlet to its content view, and a segue, a
  connection or an accessibility setting inside that content view, which is not in the nib.
* **In a table or a collection view:** two cells with the same reuse identifier, which stop `ibtool`
  too, but not if one of them is the header or the footer of the table: it then keeps one of them.
* **Prototype cells in a bar**, such as a table in the title view of a navigation item.
* **An outlet to a background view that is left out**, because it is inside a table or a cell. `ibtool`
  leaves the outlet out too, without a message.
* **The controllers of a search or an activity**, a navigation controller inside another, and a
  controller that two others hold. In a split view controller, the relationships `primary`,
  `secondary` and `inspector`, which `ibtool` leaves out without a message.
* **In an effect view, a web view or a map view:** a style of a blur or a vibrancy, a type of a map
  or a format of pixels that is not in [this list](STORYBOARDS.md#effect-views), and a web
  view without a configuration, which stops `ibtool` too. Also a constraint between the content view
  of an effect view and a view outside it: `ibtool` compiles it, but the app stops when it loads the
  nib.
* **In a gesture recognizer:** more than one action or segue, of which `ibtool` keeps the last, and
  a direction, a button or a kind of touch that it does not know.
* **In a bar.** `ibtool` drops these or writes something else, without a message: the groups of
  buttons at the leading and the trailing side, all but the last of the actions and segues of one
  button, the size classes of a button, and a style, a system item or a customization that it does
  not know, such as `prominent` or `close`.
* **The action of a menu's command to an object of another scene.** `ibtool` keeps only its name.

These give a warning. `ibtool` drops the same things, most of them without a message:

* **An outlet or an action that leads to another scene** or to something that is not in the document.
  Copying a view to another scene can leave such a connection behind.
* **A prototype cell, or a header or a footer of a collection view, without a reuse identifier**,
  because no program can ask for it.
* **A table cell without a reuse identifier as the header or the footer of a table** where `ibtool`
  takes it for a prototype cell. See [the rules for tables](STORYBOARDS.md#table-views).
* **A background view inside a table or a cell** in the document. An outlet to a view beside the
  controller works, which is how Interface Builder sets one.
* **In the appearance of a bar**, such as `standardAppearance`: the colour, the effect and the
  image of the background, the shadow, and everything in the appearance of its buttons and items.
  `ibtool` of Xcode 27.2 keeps only the text attributes of the titles and their offset.
* **Of a bar and its buttons:** what a nib has no place for, such as `hidesBackButton`,
  `backButtonTitle` and `subtitle` of a navigation item, and `selected` of a button.
  `hidesBarsOnTap` only works together with `hidesBarsOnSwipe`.
* **In a segue:** what its kind has no use for, such as `modalPresentationStyle` of a `show` segue
  and the class of an `embed` segue, and the views that get touches beside a popover.
* **In a placeholder for a scene of another storyboard:** everything but its class and what it
  refers to.
* **In an image picker:** its `sourceType`.
* **In a gesture recognizer:** `name`, `scale`, `rotation`, the scroll types of a pan, and the
  buttons of a mouse for anything but a tap. For `requiresExclusiveTouchType`, `ibtool` writes the
  value of `delaysTouchesEnded` in a storyboard, and always true in a xib.
* **In an effect view:** the style of a vibrancy whose blur is not a material of the system, and the
  tint of the content of a vibrancy, which is always white or, for a label, black or white.
* **The content configuration of a cell** in Interface Builder, for a prototype cell and for a cell of
  a collection view. In a static cell with one, the views and the colours of its content view, and an
  image in the configuration.
* **In a paste control:** its colours and the radius of its corners.
* **In a segmented control:** its alpha while it is off, and the title of a segment with an image.
* **In a timer:** its duration. It starts with its shortest one, the value of `minuteInterval`.
* **In a view of another framework:** `framebufferOnly`, `presentsWithTransaction` and
  `drawableAttachmentIndex` of a Metal view, the traffic on a map of only pictures, a map without
  buildings, and any rendering API of SceneKit but Metal. A web view that waits for the user to play
  only sound or only video waits for both.
* **In a menu:** every action of a command but the last. In a xib, all of them: UIKit does not
  connect the actions of a command there, also in an app built with Xcode.
* **In attributed text:** links, tab stops, lists, a writing direction, and every attribute that
  is not in [this list](STORYBOARDS.md#attributed-text). A label and a refresh control keep only their first
  paragraph style.
* **The multiplier of a constraint that is zero, negative or not a number.** It counts as 1.
* **In a button configuration of a document in `Base.lproj`:** the fonts, the colours and the rest
  of the look of an attributed title or subtitle
  ([more](STORYBOARDS.md#attributed-text)).
* **A text field or a text view that takes attributed text and has none** loses its font, its
  colour and its plain text. In a storyboard of Xcode 5 or later, it needs `usesAttributedText`.
* **A deployment target before 15.0**, which Xcode 27.2 does not support either. Storyboards and
  xibs are compiled for iOS 15 and later, so on an older system a screen can look wrong or fail
  to load. `ibtool` writes more for such a target.

This compiles, but not as with Xcode, with **no message**:

* **A font of the app in attributed text** keeps its name. `ibtool` writes the system font in its place
  if the font is not installed on the Mac, and then the app does not show its own font.
* **Attributed text of a label with more than one part**, and rarely of a text field, can have its
  shadow in the nib once where `ibtool` writes an equal one again. The screen is the same.
* **A controller that more than one container view shows** gets the size of the first one in the
  document. `ibtool` takes one of them, and not always the same.
* **Autoresizing masks in rare cases:** a view that shrinks to nothing at 0, 0 is 1000×1000 with
  `ibtool`, and in a view without a frame, a view with fractions can be a point larger or smaller.

### Colours

All other colours have exactly the values that `ibtool` writes
([more](STORYBOARDS.md#colours)). These stop the build, and all are rare:

| Colour | Why | When it happens |
| --- | --- | --- |
| CMYK | macOS converts it with a colour profile that `paron` does not have | the colour was picked with the CMYK sliders |
| A system colour of macOS (`colorSpace="catalog"`) other than `textColor` | its components can change with the Mac | the element was copied from a Mac app |
| A system colour that `paron` does not know | the table is the one of Xcode 27.2 | a newer Xcode adds a colour. Add it to `system` in `crates/paron/src/ib/colour.rs` |
| A named colour that is not in the document's `<resources>`, except as the tint of the storyboard or the background of a view | its components are not known, and `ibtool` stops too | the file was edited by hand |
| An sRGB, Display P3, Adobe RGB or custom calibrated RGB colour with an alpha over 1, or with a component over 1 when all are steps of 1/255 | `ibtool` packs these into bytes, and a number that is too large gives an unrelated colour | the file was edited by hand |

A colour of an asset catalogue compiles. An app without an `Assets.car` shows its light mode
look in dark mode too, and the build prints a warning.

## Asset catalogues

Image sets, sprite atlases, data sets, symbol sets, colour sets, sticker packs, launch images and the app icon compile
into an `Assets.car` or files beside it. The build prints a warning for each thing it leaves out. A damaged `Contents.json` stops the build.

* **A JPEG of a sprite atlas that is not sRGB, or that is stored turned.** It is not in the picture that
  the others share. `imageNamed:` finds it, and `SKTextureAtlas` finds it when the atlas has another
  image that is in the picture. There is a warning. A HEIC is by itself with `actool` too.
* **A JPEG of a sprite atlas that is cut short.** The app has it as a loose
  file, so only `imageNamed:` finds it. There is a warning. A JPEG that only lacks the marker of its end
  counts as cut short too. `actool` puts it in `Assets.car` when the header of its first
  scan is complete. It stops the build when that is cut.
* **A file of a data set for one amount of memory, a graphics feature set or a display gamut.** It is
  left out, with a warning.
* **Some parts of a symbol**: a template with a gradient, a picture, `<use>`, `<defs>` or
  `<clipPath>`, a damaged path, a style for anything but a class or the notes (`path { }`), one with `!important`,
  and a length in per cent. The app SF Symbols does not write these. Also a template whose
  Ultralight-S, Regular-S and Black-S have margins, and another drawing in it has none. The symbol is
  left out, with a warning.
* **A symbol for one language** (`locale`).
* **A launch image that is a JPEG, a HEIC or a PDF file** is left out, with a warning. `actool` turns it
  into a PNG. The same for a PDF, TIFF, GIF, BMP, JPEG 2000 or Photoshop file with the name of a PNG,
  which `actool` copies.
* **Slicing and alignment insets**, images for a size class, a
  display gamut or a language, and colours for a language.
* **Images and colours for Mac Catalyst.**
* **Six rare kinds of set**: `.glyphset`, `.iconbadgeset`, `.iconstack`, `.iconstackgroup`,
  `.modelset` and `.sidebariconset`.
* **A colour that `actool` guesses at**: one with a component that is not a number, or
  without a colour space that `paron` knows. `actool` gives the first white.
* **An Icon Composer file** (`.icon`) becomes a flat picture, with a warning. The glass, the light
  at the edges, the shadows, the translucency and the dark and the tinted variant are left out, so
  on iOS 26 and newer the icon does not have its layers. A layer that `paron` cannot read is left
  out, with a warning. `actool` stops the build there.
* **The colours of a PNG or an app icon outside sRGB**, such as a pure red in Display P3. `paron` converts
  the picture to sRGB as `actool` does, where such a colour becomes the nearest one, and prints a warning.
  `actool` also stores the picture a second time with 16 bits, for a screen that shows Display P3
  ([issue 341](https://github.com/matinzd/paron/issues/341)).
* **A PNG with one of the video profiles ITU-709 and ITU-2020.** Many colours are brighter than
  with `actool`, which reads the curve of these profiles in another way.
* **A sticker pack that `actool` leaves out.** Without a picture of 1024×768 in its icon, which is
  for the App Store, the extension has no stickers with Xcode. Paron compiles them.
* **A sticker whose file is missing** stops the build. `actool` builds a pack without an `Info.plist`, so
  the app has no stickers at all.
* **The frames of a sticker sequence** can be PNG and JPEG images. Another kind, such as GIF, stops the
  build, and so does a JPEG in print colours. A single sticker can have any kind that `actool` takes.
* **The frames of a sticker sequence in Display P3**, or in other colours than sRGB, are read as sRGB, with a
  warning. They look less bright than with `actool`, which keeps the colours of the first frame.
* **The order of stickers that the `Contents.json` of their pack does not name.** They come last, sorted
  by name. With `actool` their order can change.
* **An app that has only an extension for Messages** (`com.apple.product-type.application.messages`)
  stops the build. Put the extension into an app that can start.
* **Stickers in a catalogue of the older kind `.imagecatalog`** stop the build.
* **Text in a PDF** is drawn only when its font is in the PDF. For other text there is a warning, and
  the fix is to turn it into outlines.
* **Text in an SVG** is drawn with free fonts that have the widths of Helvetica, Times and Courier, so
  its letters look a little different. These have a warning, and turning the text into outlines helps:
  * Another font, also one that is in the SVG. `paron` takes the next name in the list that it has a
    font for, or else the one like Helvetica. `actool` takes the font of the Mac when it is the first
    name, or else Helvetica.
  * A character that the fonts do not have, such as Greek, Cyrillic, Arabic, Chinese, an emoji or a
    symbol of Apple. They have the letters of Western Europe. `paron` leaves the character out.
  * A line with its own place (a `tspan` with `x` or `y`, as Figma and Sketch write), and text on a
    path. `paron` draws them where the SVG says, and `actool` does not.
* **`actool` ignores a part of the style of text in an SVG**: italic, the word `bold`, the short
  `font` property, `textLength` and `dominant-baseline`. It also draws the weight 500 as bold. `paron`
  follows the standard, without a warning.
* **A PDF or an SVG that `paron` cannot read** ships as a loose file, with a warning. The app finds
  it only with its extension.
* **A picture of a PDF or an SVG looks a little different in some cases**: print colours (CMYK), a
  blur, a mask, and lines of a PDF without a width. In a few cases `actool` does not follow the SVG
  standard and `paron` does: `mix-blend-mode`, arcs with flags written together (`01-2`),
  `fill-opacity` without a fill, and some filters.
* **A PDF that is kept as a vector** is copied with all its pages and its rotation. iOS draws the
  first page, as with `actool`, but it turns the page. There is a warning for both.
* **The file is larger than `actool`'s**, which predicts pixels before it compresses them.
* **The large picture of an app icon is only in `Assets.car`.** When the icon has a dark or a tinted
  variant and `--standalone-icon-behavior` is `all`, `actool` also writes it as a loose file,
  `AppIcon1024x1024.png`. There is **no message**. iOS shows the icon without it.
* **Three entries that `actool` adds are not there**, with **no message**: the icon once more for
  iPhones with a screen of 1792 pixels, a second form of a HEIC picture with fewer colours, and small
  pictures together in one. The app looks the same in the iOS 27.2 simulator.
* **An app that is only for iPhones also has its icon for iPads** in the file, with **no message**.
* **Not tested: an App Store upload with an icon of many sizes.** One with a single 1024×1024 image
  works ([more](ARCHIVE.md#upload-to-app-store-connect)).

An `Assets.car` compiled on a Mac has none of these limits ([more](ASSETS.md)).

## Other files that need a compiler of Apple

* **Metal shaders and Core ML models** stop the build, which names the compiler they need. So do
  `lex`, `yacc`, `mig`, `iig`, DTrace and OpenCL sources. An app without its `default.metallib`
  would fail when it runs.
* **An intent definition, `.intentdefinition`,** has its classes in Swift only. A target in
  Objective-C stops the build, and so does an enum of the system. The app gets the definition with two
  differences from Xcode: the number of each intent, `INIntentHash`, is another one, which
  changes when the one of Xcode does, and the versions of Xcode and macOS are the ones that the file has.
  Xcode's checks of the texts are missing, such as the one for a summary that is not there.
* **A Core Data model with a condition or an expression** stops the build, which names the part:
  a fetch request template, a fetched property, a derived attribute, the condition of an index, and
  the text that Spotlight shows. A composite attribute does too.
* **A Core Data model in the binary format of old Xcode versions**, a `.xcdatamodel` with a file
  `elements` in place of `contents`. The build stops, but the error only says that a file is missing.
* **A mapping model of Core Data with some expressions** stops the build, which names the part. The
  expression for the new value of a property can have constants, paths, variables and functions, but
  no conditions (`TERNARY`, `SUBQUERY`), lists or positions (`[FIRST]`). The path to the old objects of
  a relationship can have only names, so `$source.items.@count + 1` is refused, and also a relationship
  whose name is a word of the condition language, such as `first` or `in`. When several mappings make
  objects of the entity that a relationship leads to, Xcode takes any of them, and Paron takes the one
  from the entity with the same name, or stops when there is none.
* **The warnings about a Core Data model** are the ones about inverse relationships, delete rules and
  value transformers. Xcode has more, for example about a name that `NSObject` has too. Paron also has
  two of its own: about the text of a default value that nothing uses, and about the version hash in
  the next point.
* **The version hash of a Core Data model with some names with accents.** Core Data sorts the names of
  what is in the hash, and for a few pairs, such as `reçu` and `référence` in one entity, its order is
  not fixed. The hash in the `VersionInfo.plist` can then differ from the one of Xcode. Core Data makes
  the hash again when it loads the model, and for these names the result can differ too, also with a
  model from Xcode. Paron warns about such a pair, also when one of the two is a transient property,
  which can change the order of the others. Names with only ASCII letters are never affected.
* **The order of rare names in a Core Data model.** Without a current version, the last version by its
  name counts. The order is the one of Xcode for names with only ASCII letters, digits and signs, and
  with numbers below 2^64. Any other name can have another place. The same is true for the order of
  indexes.
* **A default value that is not a URL**, such as `http://[`, for a `URI` that must have one, because its
  model is for CloudKit. Xcode stops at it. Paron takes it, and nothing reads this text.
* **The `.omo` file of a Core Data model with versions.** Xcode writes the current version a second
  time, in a form that loads faster. Paron leaves it out, and Core Data reads the `.mom` instead.
* **A texture atlas, `.atlas`, with another `TEXTURE_ATLAS_FORMAT` than `RGBA8888_PNG`** stops the
  build. An image of an atlas that is not sRGB is read as sRGB, with a warning. These images
  stop it, and Xcode takes them: a file of another format with a name that ends in `.png` or `.jpg`,
  such as a GIF or a HEIC file, and a JPEG in print colours, with arithmetic coding, or whose
  image data is cut off. Only the marker of its end can be missing, and not in a progressive one. Some
  other damage to the image data, and a cut after one of its parts, give a wrong picture without a
  warning, as with Xcode.
* **The scenes in a `.scnassets` folder** are copied and not converted, with a warning. Xcode
  makes them load faster, and changes a `.dae` file into a form that iOS can read.
* **Some substitutions of a string catalogue** (`%#@files@`) stop the build: one that varies by device
  or by width, or not at all, one in a text that varies itself, and one whose name has other signs than
  English letters, digits and `_`. Plurals work.
* **A language of a string catalogue keeps its name**, with **no message**. Xcode writes the name that is
  usual now: the texts for `kmr-TR` are in `ku-TR.lproj`, and those for `iw` in `he.lproj`. The system
  finds both.
* **A text of a string catalogue that varies in two ways at the same place**, such as by device and by
  plural, stops the build. Xcode keeps one of them, without a message. This is also true when one of
  the two has no texts, and for a way that Xcode does not know.
* **A launch screen with a part that `paron` does not know** is empty, with a warning that names the
  part. One that is compiled on a Mac is used as it is ([more](ASSETS.md)).

## Parts of a project

| Part of the project | What happens |
| --- | --- |
| A watch app | a warning, and the app for the phone does not have it |
| A target for macOS, watchOS or tvOS, and a command line tool | stops the build |
| The app that a test bundle runs in | the app is built, and the tests run without it |
| A plug-in of a Swift package, used by a target of the project | a warning: it does not run |
| The traits of a Swift package | stop the build |
| An XCFramework whose files are in a group that you are not in, on Linux | the build stops: Swift Build cannot copy it (`You don’t have permission`). `chgrp -R` helps |
| The scripts that a scheme has around its build for `clean`, and for a build or an archive those of a target that is not built | a warning: they do not run ([more](SWIFT_BUILD.md#the-scripts-of-a-scheme)) |
| A script that calls a program of a Mac that `paron` does not have, such as `/usr/bin/sips` | the script fails, and the build stops. The tools of `paron` work, also by their full path in a script for `sh` or `bash`. A `bash` script that such a script starts finds them too. Another program, a script with `#!/bin/sh` that is started by its path, and a script in Ruby or Python find them only by their names ([more](SWIFT_BUILD.md#workspaces-and-cocoapods)) |
| A script that calls a program for a Mac in the project, such as the `swiftlint` of a pod | the script fails, and the build stops with the names of all such programs. The ones that are there before the build are in a warning at its start ([more](SWIFT_BUILD.md#programs-for-a-mac)) |
| A pod whose folder is empty, although its podspec names files | stops the build before it starts, and says how to download the pod again. Without a podspec to look at, it is a warning ([more](SWIFT_BUILD.md#pods-without-their-files)) |

## Build settings

Swift Build applies the settings as Xcode does. These are left out, each with a warning that names it:

* **Sanitizers, code coverage and instruments for profiles.** The app needs a library that only Xcode
  has.
* **Link-time optimization of C and Objective-C** (`LLVM_LTO`, or `-flto`, also with a value such as
  `-flto=thin`, in `OTHER_CFLAGS` or `OTHER_CPLUSPLUSFLAGS`). The linker cannot read the files that
  clang makes for it. The build still stops when `-flto` is an option of one file (`Invalid record`),
  or beside an option that needs it, such as `-fwhole-program-vtables` or `-fsanitize=cfi`
  (`only allowed with '-flto'`). Link-time optimization of Swift works.
* **Merged libraries** (`MERGED_BINARY_TYPE`). The libraries stay separate, and the app has them.
* **Typed allocators**, also as a part of `ENABLE_ENHANCED_SECURITY`, and pointer authentication.
* **The check of a module** (`ENABLE_MODULE_VERIFIER`).

On Linux there are also no **warnings about documentation comments**, and Paron does not say so. The
open clang can crash in this check, so `CLANG_WARN_DOCUMENTATION_COMMENTS` is `NO` unless the command
line sets it. The app is the same. A project that turns the check on with an option for clang, such as
`-Wdocumentation` or `-Weverything` in `OTHER_CFLAGS` or `WARNING_CFLAGS`, still has it, and clang can
crash.

A setting on the command line with a condition, such as `NAME[sdk=iphoneos*]=value`, stops the build.
Xcode takes the condition as a part of the value.

`-showBuildSettings` shows the settings of the project and the ones that `paron` knows. Xcode shows
its defaults too. On a Mac, it is Xcode that shows them.

## Projects and toolchain

* **Only a part of the App Intents is in `Metadata.appintents`**, which Siri, Shortcuts and Spotlight
  read. A warning names each thing that they do not find: an intent with an `EntityCollection`, an
  `EntityIdentifier` or an `IntentWidgetFamily`, or with a link to a name such as `exämple.com` as a
  default value; a `SyncableEntity` or an `OwnershipProvidingEntity`; and an entity as a text or a
  file for another app ([more](SWIFT_BUILD.md#app-intents)).
* **Two mistakes with App Intents have no message**, and Xcode stops then: a property with the key of
  another type for Spotlight, such as a `Date` with `\.title`, and a parameter whose schema needs
  images, sounds or films, when its content type has no name in Swift, such as
  `UTType("com.example.note")` or `UTType(filenameExtension: "png")`.
* **Siri only knows the exact phrases of an App Shortcut.** Xcode also makes a model for phrases that
  are nearly the same. A warning says so, and `APP_SHORTCUTS_ENABLE_FLEXIBLE_MATCHING = NO` takes it
  away.
* **On-demand resources of a catalogue** are in the app itself, without their tags, with a warning.
* **A PNG that is not in a catalogue** is copied as it is. Xcode makes it smaller. iOS reads both.
* **The `Info.plist` names the Xcode of the SDK**, in `DTXcode` and `DTXcodeBuild`, although `paron`
  built the app. An SDK that an older `paron` prepared does not say it: then the keys are left out,
  with a warning when you archive for a device. On Linux, `BuildMachineOSBuild` is always left out, with **no
  message**. The description of App Intents must name an Xcode too, and has the `99T999` of Swift
  Build.
* **In a build for the simulator, a framework has the identifier of an app** in its entitlements, and
  the signature of an app can have an empty list of them. An app also keeps the entitlements that
  are only for a Mac there. Xcode writes none of these. The simulator does not look at them.
* **An app for a device has an ad-hoc signature** when no identity is given, with a warning. Xcode
  stops such a build.
* **An app for the App Store keeps the `aps-environment` of its entitlements file**, usually
  `development`, with **no message**. Xcode takes `production` from the provisioning profile. For an app
  with push notifications, write `production` in the file before you archive.
* **On Linux, the case of the letters counts in a search path**, and in code in some places. The files
  that a project names are found in any case, and so is the folder that a downloaded Swift package
  names for a target. `#import "view.h"` in C, C++ or Objective-C finds `View.h` next to the file and
  in the search paths of the targets, with the same warning as on a Mac. It does not find it in the
  code of a Swift package, in a file that no project names, when the build makes `View.h`, or when
  the letter is not one of A to Z.
  Frameworks are found in any case too:
  `#import <openssl/ssl.h>` finds `OpenSSL.framework`. In an XCFramework, the
  framework must have the name of the XCFramework for that. `#include <endian.h>` finds `Endian.h` of
  the SDK, but only a header that is directly in its `usr/include` and has a capital letter in its
  name is found in this way. If a public header of a framework starts with such an include, write the
  right case, or the build can stop with "include of non-modular header inside framework module".
* **A `constexpr` in Objective-C++ cannot have a literal of Objective-C**, such as
  `static constexpr auto View = @17;`. The build stops with "must be initialized by a constant
  expression". Apple's clang can do this, and the open one of Swift 6.4 cannot yet. React Native
  apps have it with `react-native-screens` 4.11 to 4.23, and 4.24 has other code. In your own code,
  `static NSNumber *const View = @17;` works.
* **A C++ method that is called without an object can crash**, where the same app from Xcode goes on.
  Such a call is a mistake in C++, and the open clang leaves out the check of `this` that Apple's
  clang keeps.
* **The SDK must be supplied**, from an Xcode installation. `paron` never ships it.
* **A static library for a real iPhone links into an app for the simulator**, with **no message**. Apple's
  linker stops there. The app can then stop when it uses such a library. Ask the makers of the library
  for an XCFramework, which has one for each.
* **Swift must have the major and minor version of the SDK's compiler**. Another version is refused
  ([more](INSTALL.md#what-else-you-need)).
* **Some macros of Apple's frameworks are missing**, and a file that uses one stops the
  build with the name of the macro: `@Generable` and the others of FoundationModels, and the macros
  of TipKit. These macros work: [the table](SWIFT.md#the-macros).
* **On Linux, code that chooses a function by the processor does not link**: `target_version` and
  `__builtin_cpu_supports` in C and C++. The linker names `___init_cpu_features_resolver` or
  `___aarch64_cpu_features`, which are in a library of Apple's compiler.
* **On Linux, an app extension cannot import CoreNFC.** The build stops with "'NFCNDEFPayload' is
  unavailable in application extensions". An open source compiler has to compile this module of the
  SDK first, with the rules for an extension, and Apple's compiler has it compiled already. It is the
  only one of the iOS 27.2 SDK with this problem.
* **A deployment target before iOS 15** stops the build, also the one of a pod.
* **iOS only.** watchOS and tvOS are not supported.
* **No install command.** Use `devicectl` on a Mac or `ideviceinstaller` on Linux
  ([more](DEVICE.md#install-and-start)).
