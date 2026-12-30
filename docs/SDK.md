# Reading Apple's SDK

`paron` builds against the SDK installed with Xcode. It can also list what that SDK
contains, compare one release against another, and prepare a copy that an available
linker can read. `paron sdk` does that.

## Commands

```sh
# Inventory an installed SDK (frameworks, classes, method selectors).
paron sdk inventory --sdk "$(xcrun --sdk iphoneos --show-sdk-path)" \
    --frameworks UIKit,Foundation --out /tmp/iphoneos.json

# What changed between two inventories?
paron sdk diff /tmp/old.json /tmp/new.json

# Write a copy whose stub libraries an available linker can read.
paron sdk prepare --sdk "$(xcrun --sdk iphoneos --show-sdk-path)" --out .sdk-prepared
```

## From a Mac to Linux

```sh
paron sdk pack                            # on the Mac
paron sdk install ios-sdk-*.tar.gz        # on Linux
```

`pack` takes the SDKs for devices and for the simulator from the Xcode that `xcode-select` names,
prepares them as `prepare` does, and writes one file of about 65 MB. `install` puts them in
`~/.local/share/paron/sdks` (or in `paron/sdks` in the folder that `XDG_DATA_HOME` names), in place of
older ones. A build finds them there, after `--sdk-root` and the environment variables. Read
[what Apple's terms say](APPLE.md) first, and do not publish the file.

## Compare and prepare

`diff` exits 0 when the API is unchanged and 1 when anything was added or
removed, so it can gate a build.

`prepare` exists because current SDKs list architectures that linkers reject
(`arm64e.x1-ios`); it rewrites those *target lists* only, leaving the symbol
lists a link consumes exactly as Apple shipped them
([ADR 2](adr/0002-build-with-apples-sdk.md)). From an SDK inside Xcode it also copies
`libswiftCompatibility*.a`, which Xcode has next to its compiler: a Swift app for iOS 15.0 to
15.3 links one of them. It copies `libswiftCompatibilitySpan.dylib` too, which goes into an app that uses
`Span` on an iOS before 26. The program of an extension that has only stickers is copied too, because
such an extension has no code of its own. The `version.plist` of that Xcode is copied too, as `Xcode-version.plist`: the
`Info.plist` of an app names the Xcode of its SDK, and the App Store can ask for it. An SDK that an
older `paron` prepared can lack some of these files, so make it again before you archive an app for the
store, build stickers, or build an app with `Span` for an iOS before 26.

## What an inventory records

```json
{
  "sdk": { "name": "iphoneos27.2", "version": "27.2", "build": "24B8118",
           "display_name": "iOS 27.2", "source": "headers" },
  "frameworks": {
    "UIKit": { "classes": { "UIView": { "superclass": "UIResponder",
                                        "methods": ["addSubview:", "..."] } } }
  }
}
```

Only *selectors* are recorded — the stable, comparable part of the API.
Metadata comes from whichever plist format the SDK uses: `SDKSettings.plist` is
binary in current releases, so `paron` carries its own binary and XML plist
readers.
