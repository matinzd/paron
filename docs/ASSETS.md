# Assets and storyboards

This is about Linux. On a Mac, Xcode compiles these files.

`actool` compiles `.xcassets` into `Assets.car`, and `ibtool` compiles a
`.storyboard` into a `.storyboardc` and a `.xib` into a `.nib`. `paron` compiles
simple storyboards itself ([`STORYBOARDS.md`](STORYBOARDS.md) records the
format and what is refused), and the images, colours and app icon of a catalogue. There
are three ways to build an app that needs these compilers:

**1. Compile once on a Mac, commit the artefact.** The compiled form is a static
file the app reads; regenerate it when the sources change.

```sh
actool --output-format human-readable-text --compile Resources \
    --target-device iphone --platform iphonesimulator \
    --minimum-deployment-target 17.0 App/Assets.xcassets
git add Resources/Assets.car
```

`paron` picks an `Assets.car` sitting beside its `Assets.xcassets` (or a
`Main.storyboardc` beside `Main.storyboard`, or a `View.nib` beside `View.xib`) and
ships *that* instead of the
source, so the project does not even have to change.

**2. Compile on a Mac as part of the build.** A script phase of the project runs any
command, so a project can fetch the artefacts from a Mac over `ssh` — or a macOS
CI job can compile them and hand them to the Linux build.

**3. Let `paron` compile it.** Image sets, colour sets and the app icon compile into an
`Assets.car`:

* PNG, JPEG and HEIC images, by scale and by device (iPhone, iPad, CarPlay), with
  rendering intents and with variants for light, dark and high contrast, in folders with
  or without a namespace.
* PDF and SVG images, which many apps use for icons. `paron` draws them at 1x, 2x and 3x, and
  stores the file too, as `actool` does. With `preserves-vector-representation`, the system can
  draw the file itself at a larger size.
* Colours, with the same variants and with one for Display P3, and system colours. The
  accent colour of the target becomes the app's tint, and a widget gets its background colour.
* The app icon that `ASSETCATALOG_COMPILER_APPICON_NAME` names, from one 1024×1024 image or one
  image for each size. `Info.plist` gets
  the `CFBundleIcons` entries that `actool` would give. With
  `ASSETCATALOG_COMPILER_STANDALONE_ICON_BEHAVIOR = none`, only `Assets.car` has the icon,
  and with `all` there is a file for each size too.
* An Icon Composer file, `.icon`, as the app icon. `paron` draws its layers as one flat picture of
  1024×1024 pixels, without the glass ([below](#icon-composer-files)).

An image that does not compile ships as a loose file under the name `imageNamed:` tries,
for example `Sample@2x.png`, and the build prints a warning. The app finds a PNG that way.

The result was compared with `actool`'s in the iOS 27.2 simulator: the same images load
for each scale, device and appearance, a colour has the same components, and the icon
shows on the home screen.
[`CAR.md`](CAR.md) records the format.

A PDF or an SVG is drawn by [hayro](https://github.com/LaurenzV/hayro) and
[resvg](https://github.com/linebender/resvg), on a Mac too. The pictures are not the same
as `actool`'s bit for bit, but the difference is hard to see. In 355 open source icons (68 PDF and
287 SVG), at three sizes, the average difference of a pixel is less than 1 of 255. The largest is at
the edges of shapes. The tests compare each picture in
[`fixtures/VectorImages`](../fixtures/VectorImages) with the one of `actool`.
[`LIMITATIONS.md`](LIMITATIONS.md#asset-catalogues) says what differs more.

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

A launch storyboard compiles like any other one. When it has a part that `paron` does not know, the
app gets an empty launch screen, with a warning, and the build goes on.

What is left out or stops the build is in [`LIMITATIONS.md`](LIMITATIONS.md).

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
