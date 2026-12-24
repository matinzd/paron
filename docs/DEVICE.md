# Signing, installing and running on a device

## Signing

This is about Linux. On a Mac, Xcode signs with the keychain and the settings of the project
([`USAGE.md`](USAGE.md#on-a-mac)).

**Signing works** with an identity, and ad-hoc without one. Ad-hoc:

```
$ codesign --verify --deep --strict HelloIOSObjC.app
HelloIOSObjC.app: valid on disk
HelloIOSObjC.app: satisfies its Designated Requirement
```

With `--identity <p12>[:password]`, `--certificate-chain <pem>` and
`--profile <mobileprovision>` the bundle is signed with a real Apple
Development certificate — `paron` assembles the CMS `SignedData` itself, because
`openssl cms` cannot emit what Apple's verifier reads:

```
$ codesign -dv HelloIOSObjC.app
Authority=Apple Development: <developer name> (<certificate id>)
Authority=Apple Worldwide Developer Relations Certification Authority
Authority=Apple Root CA
TeamIdentifier=<TEAMID>
Info.plist entries=11
Sealed Resources version=2 rules=10 files=1
```

`PARON_IDENTITY` holds the same `<p12>[:password]` value and is the default for
`--identity` when building with `-sdk iphoneos`. Simulator builds ignore it. `paron doctor` checks that the file exists.

Two details cost real time and are worth knowing: only certificates that
actually **issued** the leaf can be in the chain (a keychain holds several
generations of the intermediate, and the wrong one fails verification with no
explanation, so `paron` drops them), and
the two Apple-specific signed attributes (`1.2.840.113635.100.9.1`, `…9.2`)
must **not** be added — with them a verifier reports the signature as modified.

## Installing

**Installing works.** A bundle built and signed on Linux installs and launches
on a device:

```
$ xcrun devicectl device install app --device <udid> HelloIOSObjC.app
App installed:
• bundleID: com.example.hello-ios-objc
$ xcrun devicectl device process launch --device <udid> com.example.hello-ios-objc
Launched application with com.example.hello-ios-objc bundle identifier.
```

Signing takes `--identity`, `--certificate-chain` and `--profile`; `paron`
picks the newest still-valid certificate out of the PKCS#12 (a keychain
accumulates years of them, and the first is usually the oldest), selects the
entitlements the app actually asks for, resolves a wildcard profile's
`application-identifier`, and seals the entitlements in both the XML and DER
forms. The install itself is `devicectl` on macOS or `ideviceinstaller` on a
Linux host with the device attached.

## Running on a device

Building and signing are not quite the end of the story: the app has to behave on
a current system. Two things bit the fixture, and both come from iOS, not from
`paron`:

* **The scene lifecycle is mandatory.** An app that only implements
  `UIApplicationDelegate` is *terminated at launch* on iOS 26 and later — not
  warned about. The system evaluates it in
  `__UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption` and traps
  (`EXC_BREAKPOINT`). A working app declares `UIApplicationSceneManifest` in its
  `Info.plist` and implements `UIWindowSceneDelegate`, creating its window in
  `scene:willConnectToSession:options:`.
* **`NSLocalizedString` returns `nil` without a strings table**, so
  `label.text = NSLocalizedString(@"…", nil)` gives a blank screen rather than the
  key. Use a literal, or ship the `.lproj` the string lives in.

When something goes wrong on the device, the console says little and the crash
report says everything:

```sh
# Stream the app's output while it runs
xcrun devicectl device process launch --console --device <udid> <bundle-id>

# Pull the crash reports
xcrun devicectl device copy from --device <udid> \
    --domain-type systemCrashLogs --source . --destination ./crashes
```

The `.ips` report is JSON after the first line: `exception.type` names the signal
(`EXC_BREAKPOINT` is a trap, not a bad access) and the faulting thread's symbol
names usually say which runtime rule fired.
