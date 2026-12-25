---
title: Archive an app
description: Make an .xcarchive and an .ipa file.
order: 70
group: Guides
---

```sh
paron xcodebuild archive -project MyApp.xcodeproj -target MyApp \
    -configuration Release -sdk iphoneos \
    -archivePath build/MyApp.xcarchive --ipa build/MyApp.ipa
```

`-archivePath` is the folder for the archive. `--ipa` also writes an `.ipa` file, and is an option of Paron that `xcodebuild` does not have.

With `-scheme`, the configuration is the one that the scheme archives with, usually `Release`. With `-target`, it is the default of the project. `-configuration Release` is stronger than both.

To sign the archive, add the options from [Run on a device](device.md#build-and-sign).

## What is different from Xcode

- There is no `.dSYM` file, and the app keeps its symbols. Each gives a warning.
- An archive is for an app. Paron stops with an error for a framework.
- The `Info.plist` does not say which Xcode built the app, because Paron did.

> [!WARNING]
> **An upload to the App Store is not tested**
>
> Do not rely on Paron for a store build yet.
