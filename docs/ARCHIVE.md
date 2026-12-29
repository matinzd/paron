# Archive an app

Make an .xcarchive and an .ipa file.

```sh
paron xcodebuild archive -project MyApp.xcodeproj -scheme MyApp \
    -configuration Release -sdk iphoneos \
    -archivePath build/MyApp.xcarchive --ipa build/MyApp.ipa
```

`-archivePath` is the folder for the archive. `--ipa` also writes an `.ipa` file, and is an option of Paron that `xcodebuild` does not have.

Without `-configuration`, Paron takes the one that the scheme archives with, usually `Release`. On Linux, `-target` works too. On a Mac, Xcode needs a scheme.

To sign the archive on Linux, add the options from [Run on a device](DEVICE.md#build-and-sign). The App Store needs an Apple Distribution certificate, and a profile for App Store Connect. An app from a development certificate only works on your own devices.

## What is different from Xcode

The archive has the same files, with a `.dSYM` for each program. Two `.ipa` files of the same build are the same bytes, because their entries have a fixed time. These are different on Linux:

- An archive is for an app. Paron stops with an error for a framework.
- `DTXcode` and `DTXcodeBuild` in the `Info.plist` name the Xcode that the SDK comes from, because Paron built the app. `BuildMachineOSBuild` is left out, because Linux has no version of macOS.

> [!WARNING]
> **An upload to the App Store is not tested**
>
> Do not rely on Paron for a store build yet.
