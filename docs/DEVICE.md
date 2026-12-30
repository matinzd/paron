# Run on a device

Sign the app with your Apple Development certificate, and install it on an iPhone.

An iPhone only installs an app that is signed with a certificate, and with a provisioning profile that names the device. You get both from your Apple developer account.

## What you need

| File | What it is |
| --- | --- |
| `identity.p12` | Your Apple Development certificate with its private key, exported from Keychain Access |
| `chain.pem` | The certificates of Apple that issued yours |
| `app.mobileprovision` | The provisioning profile |

Signing uses `openssl`. `paron doctor` says if it is missing. Paron gives it the password in a way that other users of the computer cannot see. Before a build, Paron opens the certificate, so a wrong password stops the build at its start.

Make `chain.pem` from the [certificates that Apple publishes](https://www.apple.com/certificateauthority/). `G3` issues the ones for development and for the App Store:

```sh
curl -s https://www.apple.com/certificateauthority/AppleWWDRCAG3.cer | openssl x509 -inform DER > chain.pem
curl -s https://www.apple.com/appleca/AppleIncRootCertificate.cer | openssl x509 -inform DER >> chain.pem
```

The build prints a warning when the certificate that issued yours is not in the file. It stops before it compiles anything when it cannot read one of the three files.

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
- **The screen has no texts.** `NSLocalizedString` returns `nil` when the app has no table of strings. Use a text in the code, or add the `.lproj` folder.
- **Something else.** The crash report says more than the console. Copy the reports from the device to your Mac:

```sh
xcrun devicectl device copy from --device <udid> \
    --domain-type systemCrashLogs --source . --destination ./crashes
```

The report is JSON after its first line. `exception.type` names the signal, and the names in the thread that stopped usually say which rule of iOS it broke.

To see what the app prints while it runs, start it with `--console`:

```sh
xcrun devicectl device process launch --console --device <udid> com.example.myapp
```

## How Paron signs

`codesign --verify --strict` of Apple accepts the result:

```
$ codesign -dv HelloIOSObjC.app
Authority=Apple Development: <developer name> (<certificate id>)
Authority=Apple Worldwide Developer Relations Certification Authority
Authority=Apple Root CA
TeamIdentifier=<TEAMID>
Info.plist entries=11
Sealed Resources version=2 rules=10 files=1
```

- **The signature.** Paron writes the CMS `SignedData` itself, because `openssl cms` cannot make what the check of Apple reads. The two signed attributes of Apple (`1.2.840.113635.100.9.1` and `…9.2`) must not be in it: with them, the check says that the signature was changed.
- **The chain.** Only certificates that issued yours can be in it. A keychain has several generations of the one in the middle, and a wrong one fails without a reason, so Paron leaves it out.
- **The entitlements.** Paron takes the ones that the app asks for, puts the identifier of the app in the place of the wildcard of a profile, and writes them as XML and as DER.
- **The simulator** needs no identity, so a build for it ignores `PARON_IDENTITY`. `paron doctor` checks that the file exists.
