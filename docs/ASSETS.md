# Assets and storyboards

`actool` compiles `.xcassets` into `Assets.car`, and `ibtool` compiles a
`.storyboard` into a `.storyboardc` and a `.xib` into a `.nib`. `xcp` compiles
simple storyboards itself ([`STORYBOARDS.md`](STORYBOARDS.md) records the
format and what is refused). For the rest, there are three ways to build an app that
needs these compilers:

**1. Compile once on a Mac, commit the artefact.** The compiled form is a static
file the app reads; regenerate it when the sources change.

```sh
actool --output-format human-readable-text --compile Resources \
    --target-device iphone --platform iphonesimulator \
    --minimum-deployment-target 17.0 App/Assets.xcassets
git add Resources/Assets.car
```

`xcp` picks an `Assets.car` sitting beside its `Assets.xcassets` (or a
`Main.storyboardc` beside `Main.storyboard`, or a `View.nib` beside `View.xib`) and
ships *that* instead of the
source, so the project does not even have to change.

**2. Compile on a Mac as part of the build.** A `PBXShellScriptBuildPhase` runs any
command, so a project can fetch the artefacts from a Mac over `ssh` — or a macOS
CI job can compile them and hand them to the Linux build.

**3. Let `xcp` ship what it can.** An uncompiled catalogue does not have to stop
the build: `xcp` copies each image set out as a loose file — `Sample.imageset`
becomes `Sample.png`, its 2x and 3x entries `Sample@2x.png` and `Sample@3x.png` —
and `imageNamed:` looks for exactly that when the bundle carries no `Assets.car`.
The app needs no change.

An `AppIcon.appiconset` is carried too: its images are copied out as
`AppIcon60x60@2x.png` and friends, and `Info.plist` gains a `CFBundleIcons` entry
naming `AppIcon60x60`, which is what the launcher reads when there is no
catalogue. Both paths were checked on a simulator: the app draws its image and its
icon appears on the home screen.

The writer is `xcp::assets::car`: it emits a rendition (prologue, attribute table, `MLEC`,
pixel frame) that reproduces `actool`'s own bytes for small images, and rewrites
the archive around it, which the simulator draws correctly. A whole catalogue also
needs the 16-bit key an image set is looked up by, which is still open — see
[`CAR.md`](CAR.md).

A launch storyboard does not need a compiler: when
no compiled one ships beside the sources, the bundle's plist gets the file-free
`UILaunchScreen` dictionary instead, so the app launches with a blank launch
screen rather than failing.

What is left out or stops the build is in [`LIMITATIONS.md`](LIMITATIONS.md).
