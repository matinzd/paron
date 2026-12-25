---
title: Run on a device
description: Sign the app with your Apple Development certificate, and install it on an iPhone.
order: 40
group: Start
---

An iPhone only installs an app that is signed with a certificate, and with a provisioning profile that names the device. You get both from your Apple developer account.

## What you need

| File | What it is |
| --- | --- |
| `identity.p12` | Your Apple Development certificate with its private key, exported from Keychain Access |
| `chain.pem` | The certificates of Apple that issued yours |
| `app.mobileprovision` | The provisioning profile |

Signing uses `openssl`.

> [!NOTE]
> **This is for Linux**
>
> On a Mac, Xcode signs the app with your keychain and the settings of the project. You do not need these files, only this command before [Install and start](#install-and-start):
>
> ```sh
> paron xcodebuild -project MyApp.xcodeproj -target MyApp -configuration Debug \
>     -sdk iphoneos build
> ```

## Build and sign

```sh
export PARON_IDENTITY=identity.p12:password
paron xcodebuild -project MyApp.xcodeproj -target MyApp -configuration Debug -sdk iphoneos \
    --certificate-chain chain.pem --profile app.mobileprovision build
```

`--identity` does the same as `PARON_IDENTITY`, but a password on the command line is visible to other programs.

If the file has more than one certificate, Paron takes the newest one that is still valid.

Without an identity the app gets an ad-hoc signature, and the build prints a warning. A device does not install such an app.

## Install and start

On a Mac, use `devicectl`:

```sh
xcrun devicectl device install app --device <udid> \
    .build/Build/Products/Debug-iphoneos/MyApp.app
xcrun devicectl device process launch --device <udid> com.example.myapp
```

On Linux, connect the iPhone and use [`ideviceinstaller`](https://github.com/libimobiledevice/ideviceinstaller). Paron has no install command of its own.

## If the app stops at once

- **It has no scenes.** iOS 26 and later stop an app that only has a `UIApplicationDelegate`. Add `UIApplicationSceneManifest` to the `Info.plist`, and create the window in a `UIWindowSceneDelegate`.
- **Something else.** The crash report says more than the console. Copy the reports from the device to your Mac:

```sh
xcrun devicectl device copy from --device <udid> \
    --domain-type systemCrashLogs --source . --destination ./crashes
```
