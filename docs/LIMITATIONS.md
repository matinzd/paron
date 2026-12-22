# Known limitations

What `xcp` cannot do yet. When something is not supported, the build stops and names it. It
prints a warning when the app still works without it. The exceptions are marked **no
message**. What is planned is in [`PLAN.md`](PLAN.md).

## Storyboards and xibs

These stop the build. A `.storyboardc` or `.nib` compiled on a Mac and placed beside the
source is used in its place ([`ASSETS.md`](ASSETS.md)).

* **Menus** and **attributed text**, also in the title of a button.
* **A button style other than plain, gray, tinted and filled.** `ibtool` of Xcode 27.2
  does not know another one either: it drops the style without a message.
* **Popover segues, and a segue from anything but a button, a text field or a container
  view.**
* **Size class variations, the keyboard layout guide and `lastBaseline`.**
* **Any view but a plain view, a label, a button, a text field, an image view and a container
  view.** For example a switch, a slider, a stack view, a scroll view, a table view or a date
  picker.
* **Controllers other than a view controller and a navigation controller**, a navigation
  controller inside another, the bar's style, bars that hide themselves, bar button items,
  tab bar items and gesture recognizers.

### Colours

All other colours have exactly the values that `ibtool` writes
([`STORYBOARDS.md`](STORYBOARDS.md#colours)). These stop the build, and all are rare:

| Colour | Why | When it happens |
| --- | --- | --- |
| CMYK | macOS converts it with a colour profile that `xcp` does not have | the colour was picked with the CMYK sliders |
| A system colour of macOS (`colorSpace="catalog"`) | `xcp` builds for iOS | the element was copied from a Mac app |
| A system colour that `xcp` does not know | the table is the one of Xcode 27.2 | a newer Xcode adds a colour. Add it to `system` in `crates/xcp/src/ib/colour.rs` |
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
* **A colour that `actool` guesses at**: one with a component that is not a number, or
  without a colour space that `xcp` knows. `actool` gives the first white.
* **Icon Composer files** (`.icon`) are copied into the app as they are, so the app has a
  blank icon.
* **PDF and SVG images, and a PNG that is not sRGB** ship as loose files. The app finds such
  a PNG by its name. It does not find the others without their extension.
* **The file is larger than `actool`'s**, which predicts pixels before it compresses them.
* **A single 1024×1024 icon is not resized into loose files**: **no message**. The home
  screen takes it from `Assets.car`.
* **Not tested: a real device and an App Store upload.** The iOS 27.2 simulator is where the
  file was checked.

An `Assets.car` compiled on a Mac has none of these limits ([`ASSETS.md`](ASSETS.md)).

## Other files that need a compiler of Apple

* **Metal shaders, Core Data models, Core ML models and intent definitions** stop the build,
  which names the compiler they need. An app without its `default.metallib` or `.momd` would
  fail when it runs. `XCP_IGNORE_UNCOMPILED_SOURCES` and `XCP_COPY_UNCOMPILED_RESOURCES`
  override this.

## Projects and toolchain

* **The SDK must be supplied**, from an Xcode installation. `xcp` never ships it.
* **Swift must have the major and minor version of the SDK's compiler**, 6.4 for an Xcode 27
  SDK. Another version is refused ([`USAGE.md`](USAGE.md#the-swift-toolchain)).
* **A Swift package that depends on other packages or declares resources** is refused.
* **iOS only.** watchOS and tvOS are not supported.
* **No install command.** Use `devicectl` on a Mac or `ideviceinstaller` on Linux
  ([`DEVICE.md`](DEVICE.md#installing)).
