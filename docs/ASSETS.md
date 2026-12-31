# Storyboards and assets

Build an app that has storyboards, xibs or an asset catalogue.

> [!WARNING]
> **This part is experimental**
>
> On Linux, Paron has its own compilers for these files, and they do not know everything that Xcode's know. A build that uses them prints one line that says so. On a Mac, Xcode compiles them.

## Let Paron compile them

You do not have to do anything. Paron compiles the storyboards, xibs and asset catalogues of a target during the build. What it does not know stops the build with its name, or gives a warning if the app still works without it. The [known limitations](LIMITATIONS.md#storyboards-and-xibs) have the list, and [Coverage](COVERAGE.md) has every feature by name.

A launch storyboard compiles like any other one. When it has a part that Paron does not know, the app gets an empty launch screen, with a warning, and the build goes on.

## Or compile them once on a Mac

If Paron cannot compile a file, use the result of Apple's compiler. Put the compiled file beside the source, and Paron copies it into the app. You do not have to change the project.

| Source | Compiled file beside it |
| --- | --- |
| `Assets.xcassets` | `Assets.car` |
| `Main.storyboard` | `Main.storyboardc` |
| `View.xib` | `View.nib` |

For an asset catalogue, run this on the Mac:

```sh
xcrun actool --output-format human-readable-text --compile Resources \
    --target-device iphone --platform iphoneos \
    --minimum-deployment-target 17.0 Resources/Assets.xcassets
```

Compile the file again when you change the source. Paron does not notice that the two are different.

A script phase of the project can do this too: it runs any command, so it can get the files from a Mac over `ssh`.

## What an asset catalogue can have

Image sets, sprite atlases, data sets, symbol sets, colour sets and the app icon compile into an `Assets.car`:

* PNG, JPEG and HEIC images, by scale and by device (iPhone, iPad, CarPlay), with
  rendering intents and with variants for light, dark and high contrast, and for left-to-right and
  right-to-left languages, in folders with or without a namespace. The system turns an image that is
  only for one direction around for the other one.
* PDF and SVG images, which many apps use for icons. `paron` draws them at 1x, 2x and 3x, and
  stores the file too, as `actool` does. With `preserves-vector-representation`, the system can
  draw the file itself at a larger size.
* Sprite atlases, for `SKTextureAtlas` and for `imageNamed:`. Their images share a few large pictures,
  one for each scale, device and appearance, and empty edges are cut off.
* Data files of any kind, which an app reads with `NSDataAsset`, by device. A file gets the type in
  `Contents.json`, or else the one that macOS has for its extension, such as `public.json`.
* Custom symbols: the templates that the app SF Symbols exports, of the versions 1 to 7. They have
  their weights and sizes, layers with colours, margins and rendering mode, and variants by device,
  appearance and direction of the language. The system makes the weights that a template does not
  have. A template that `actool` refuses stops the build here too, with the same reason.
* Colours, with the same variants and with one for Display P3, and system colours. The
  accent colour of the target becomes the app's tint, and a widget gets its background colour.
* The app icon that `ASSETCATALOG_COMPILER_APPICON_NAME` names, from one 1024×1024 image or one
  image for each size, with a dark and a tinted picture. `Info.plist` gets
  the `CFBundleIcons` entries that `actool` would give. With
  `ASSETCATALOG_COMPILER_STANDALONE_ICON_BEHAVIOR = none`, only `Assets.car` has the icon,
  and with `all` there is a file for each size too.
* The icons that the app can change to, from `ASSETCATALOG_COMPILER_ALTERNATE_APPICON_NAMES`, or all of
  them with `ASSETCATALOG_COMPILER_INCLUDE_ALL_APPICON_ASSETS`. An app for iOS 14 or older also gets
  their files for the home screen. A name without an icon gives a warning, where `actool` says
  nothing.
* The launch images that `ASSETCATALOG_COMPILER_LAUNCHIMAGE_NAME` names, which old apps have beside a
  launch storyboard. Each becomes a file of the app, and `Info.plist` gets the `UILaunchImages`
  entries that `actool` would give. A picture that is not a PNG is left out, with a warning.
* Sticker packs for Messages, with single stickers and sequences of pictures, which become one PNG that
  moves, and the icon of the pack. The SDK must have the program of such an extension
  ([more](SDK.md#compare-and-prepare)).
* An Icon Composer file, `.icon`, as the app icon. `paron` draws its layers as one flat picture of
  1024×1024 pixels, without the glass ([below](#icon-composer-files)).

An image that does not compile ships as a loose file under the name `imageNamed:` tries,
for example `Sample@2x.png`, and the build prints a warning. The app finds a PNG that way.

The result was compared with `actool`'s in the iOS 27.2 simulator: the same images load
for each scale, device and appearance, a colour has the same components, and the icon
shows on the home screen.
The format is in [its own document](CAR.md).

A PDF or an SVG is drawn by [hayro](https://github.com/LaurenzV/hayro) and
[resvg](https://github.com/linebender/resvg), on a Mac too. The pictures are not the same
as `actool`'s bit for bit, but the difference is hard to see. In 355 open source icons (68 PDF and
287 SVG), at three sizes, the average difference of a pixel is less than 1 of 255. The largest is at
the edges of shapes. The tests compare each picture in
[`fixtures/VectorImages`](../fixtures/VectorImages) with the one of `actool`.
The [known limitations](LIMITATIONS.md#asset-catalogues) say what differs more.

A symbol is not a picture: `Assets.car` has the drawings as small SVG files, and the system draws them.
`paron` writes the same files as `actool`, and the tests compare them for each template in
[`fixtures/Symbols`](../fixtures/Symbols). `actool` also adds pictures of a symbol for text of 15, 17
and 20 points. `paron` leaves them out, so the system draws these sizes itself as well. With 26
templates of Apple, each in 104 sizes, weights and colours in the iOS 27.2 simulator, no pixel
differed by more than 1 of 255. In a drawing with straight edges that end within a pixel, those edges can
differ in these three sizes.

Text in an SVG is drawn with the Foxit fonts of [PDFium](https://pdfium.googlesource.com/pdfium/),
which are in `paron` itself. So a picture is the same on each computer, whatever fonts that has.
[`scripts/make-text-fonts.py`](../scripts/make-text-fonts.py) makes the files in
[`crates/vector/fonts`](../crates/vector/fonts), and their licence is there too.

### Icon Composer files

A `.icon` is a folder with an `icon.json` and the images of its layers. `actool` gives iOS 26 the
layers, and older systems a picture of them. `paron` makes only a picture. These rules were
measured with about 150 icons that `actool` of Xcode 27.2 compiled:

* The canvas has 1024 points, and a layer is in its middle with its own size. The position of a
  group scales and moves the positions of its layers. The first layer and the first group are at
  the top.
* The value for the iPhone and iPad (`iOS`, then `square`) comes before the one for any device. A
  property without variants comes before the variants.
* A fill replaces the colours of a layer. In an SVG it fills each shape, also one with
  `fill="none"`.
* The gradient of a background starts at 10% of the height and ends at 90%, whatever its direction
  is. The one of a layer follows its direction, and is slower at both ends.
* An automatic gradient has the given colour and a second one. In Display P3, `paron` mixes the
  given colour with 20%, 25% or 30% white, more for a brighter colour, and makes the result 20%
  more saturated. Above a brightness of 75% it takes 90% of the colour instead.
* A blend mode of a layer works in its group only. `soft-light` has another formula than on the web.

In the icons without glass and shadows, the pictures differ by 1 of 255 on average. The test
compares [`fixtures/IconComposer`](../fixtures/IconComposer) with the picture of `actool`.

The format of a compiled storyboard is in [its own document](STORYBOARDS.md) too.

## Texture atlases

A folder `Coins.atlas` with `.png` and `.jpg` images is a texture atlas of SpriteKit. It is not a part of an asset catalogue.
The app gets a folder `Coins.atlasc` with a few large pictures, and a property list with the place of each
image. There is a picture for each ending of a name: none, `@2x`, `@3x`, `~ipad`, `~iphone`, `@2x~ipad`,
`@2x~iphone` and `@3x~iphone`.

When two images have the same name, such as `coin.png` and `sub/Coin.jpg`, SpriteKit takes one of them, and not always the one that it
takes from Xcode's atlas. The build gives a warning.

Two things are not the same as in the folder that Xcode makes:

* The images are at other places in the large pictures. Xcode also turns an image on its side when it fits better so.
  `paron` does not, so a few atlases have more pictures.
* Each picture has a number of its own, such as `Coins.1.png` and `Coins.2@2x.png`. Xcode begins again for each
  ending: `Coins.1.png` and `Coins.1@2x.png`. SpriteKit then takes the second one in the place of the first one, so an
  image that is only there for 1x shows a part of another image. With `paron` it shows the right one.

The pixels, the sizes and the names were compared in the iOS 27.2 simulator, on an iPhone and on an iPad. They are the
same for all images that Xcode's atlas shows right. Only the pixels of a `.jpg` can differ a little, most of all at sharp
edges between colours, because Apple has another decoder.

A build makes the atlas again when a file is new, gone or replaced. As with Xcode, it does not notice an image whose
bytes were changed in the same file. Most editors and `git` replace the file.

## Names in code

Xcode writes code for a catalogue, so that an app can say `Image(.photo)`, `Color(.brand)` and
`Text(.welcome)`. `paron` writes the same code, in the place of `actool` and `xcstringstool`:

* **Images and colours** have their names in Swift and in Objective-C, with
  `ASSETCATALOG_COMPILER_GENERATE_ASSET_SYMBOLS`, which is on by default.
  `ASSETCATALOG_COMPILER_GENERATE_SWIFT_ASSET_SYMBOL_EXTENSIONS` adds the ones for `UIImage`,
  `UIColor` and the other classes. Before iOS 17 they use the types that Xcode writes for it.
* **Texts** have names with `STRING_CATALOG_GENERATE_SYMBOLS`, which is on in new projects. Only
  texts that a person added by hand have one. `%(name)@` in a text is an argument with that name,
  and the texts of `Errors.xcstrings` are in `.Errors`.

`myPhoto` for `my-photo` is one of many rules. The tests compare more than 1000 names, and the code
of a catalogue with hundreds of texts, with those of Xcode 27.2
([`fixtures/ResourceNames`](../fixtures/ResourceNames)). When a text can't have a name, or two would
have the same one, the build stops with the message of Xcode.
