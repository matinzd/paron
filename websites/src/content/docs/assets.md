---
title: Storyboards and assets
description: Build an app that has storyboards, xibs or an asset catalogue.
order: 60
group: Guides
---

> [!WARNING]
> **This part is experimental**
>
> Paron has its own compilers for these files, and they do not know everything that Xcode's know. A build that uses them prints one line that says so.

## Let Paron compile them

You do not have to do anything. Paron compiles the storyboards, xibs and asset catalogues of a target during the build.

- **Asset catalogues:** images, colours and the app icon. Paron leaves out other kinds of set, and prints a warning for each.
- **Storyboards and xibs:** common views, controls, layout constraints and segues. Anything else stops the build with its name.

[Known limitations](limitations.md#storyboards-and-xibs) and [Coverage](coverage.md) have the details.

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

## Launch screens

Paron does not use a launch screen from a storyboard or xib, and prints a warning. The app starts with an empty launch screen that fills the whole screen. If the app also uses that storyboard for its first screen, a part that Paron does not support still stops the build. Only a launch storyboard that you compiled on a Mac is used. A launch xib is not, even a compiled one.
