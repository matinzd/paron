---
title: Archive an app
description: Make an .xcarchive and an .ipa file.
order: 70
group: Guides
---

```sh
paron xcodebuild archive -project MyApp.xcodeproj -scheme MyApp \
    -configuration Release -sdk iphoneos \
    -archivePath build/MyApp.xcarchive --ipa build/MyApp.ipa
```

`-archivePath` is the folder for the archive. `--ipa` also writes an `.ipa` file, and is an option of Paron that `xcodebuild` does not have.

Without `-configuration`, Paron takes the one that the scheme archives with, usually `Release`. On Linux, `-target` works too. On a Mac, Xcode needs a scheme.

To sign the archive on Linux, add the options from [Run on a device](device.md#build-and-sign).

## What is different from Xcode

The archive has the same files, with a `.dSYM` for each program. These are different on Linux:

- An archive is for an app. Paron stops with an error for a framework.
- The `Info.plist` does not say which Xcode built the app, because Paron did.

> [!WARNING]
> **An upload to the App Store is not tested**
>
> Do not rely on Paron for a store build yet.
