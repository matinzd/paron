# Reading Apple's SDK

`xcp` builds against the SDK installed with Xcode, so it has to be able to read
what that SDK contains — for `-showBuildSettings` output, for the framework search
paths, and to compare one SDK release against another. `xcp sdk` does that.

## Commands

```sh
# Inventory an installed SDK (frameworks, classes, method selectors).
xcp sdk inventory --sdk "$(xcrun --sdk iphoneos --show-sdk-path)" \
    --frameworks UIKit,Foundation --out /tmp/iphoneos.json

# What changed between two inventories?
xcp sdk diff /tmp/old.json /tmp/new.json

# Write a copy whose stub libraries an available linker can read.
xcp sdk prepare --sdk "$(xcrun --sdk iphoneos --show-sdk-path)" --out .sdk-prepared
```

`diff` exits 0 when the API is unchanged and 1 when anything was added or
removed, so it can gate a build.

`prepare` exists because current SDKs list architectures that linkers reject
(`arm64e.x1-ios`); it rewrites those *target lists* only, leaving the symbol
lists a link consumes exactly as Apple shipped them
([ADR 2](adr/0002-build-with-apples-sdk.md)).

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
binary in current releases, so `xcp` carries its own binary and XML plist
readers.
