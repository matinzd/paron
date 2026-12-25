# Assets and storyboards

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

**2. Compile on a Mac as part of the build.** A `PBXShellScriptBuildPhase` runs any
command, so a project can fetch the artefacts from a Mac over `ssh` — or a macOS
CI job can compile them and hand them to the Linux build.

**3. Let `paron` compile it.** Image sets, colour sets and the app icon compile into an
`Assets.car`:

* PNG, JPEG and HEIC images, by scale and by device (iPhone, iPad, CarPlay), with
  rendering intents and with variants for light, dark and high contrast, in folders with
  or without a namespace.
* Colours, with the same variants and with one for Display P3, and system colours. The
  accent colour of the target becomes the app's tint, and a widget gets its background colour.
* The app icon that `ASSETCATALOG_COMPILER_APPICON_NAME` names, from one 1024×1024 image or one
  image for each size. `Info.plist` gets
  the `CFBundleIcons` entries that `actool` would give. With
  `ASSETCATALOG_COMPILER_STANDALONE_ICON_BEHAVIOR = none`, only `Assets.car` has the icon,
  and with `all` there is a file for each size too.

An image that does not compile ships as a loose file under the name `imageNamed:` tries,
for example `Sample@2x.png`, and the build prints a warning. The app finds a PNG that way.

The result was compared with `actool`'s in the iOS 27.2 simulator: the same images load
for each scale, device and appearance, a colour has the same components, and the icon
shows on the home screen.
[`CAR.md`](CAR.md) records the format.

A launch storyboard does not need a compiler: when
no compiled one ships beside the sources, the bundle's plist gets the file-free
`UILaunchScreen` dictionary instead, so the app launches with a blank launch
screen rather than failing.

What is left out or stops the build is in [`LIMITATIONS.md`](LIMITATIONS.md).
