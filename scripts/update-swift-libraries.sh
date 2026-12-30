#!/bin/sh
# Take the libraries that an app with Swift needs on an older iOS from the Swift of swift.org for macOS,
# which is open source. Run it on a Mac when the version of Swift in the SDK changes. The files are from
# 6.4.2 now.
#
#   scripts/update-swift-libraries.sh <swift-...-RELEASE.xctoolchain>
set -eu

toolchain=${1:?usage: scripts/update-swift-libraries.sh <swift-...-RELEASE.xctoolchain>}
out=$(dirname "$0")/../crates/paron/src/swift/compatibility
span=libswiftCompatibilitySpan.dylib
for platform in iphoneos iphonesimulator; do
    # The Swift project signs with a team of its own, and not with the one of Xcode. A static library has
    # no signature.
    codesign --verify --strict -R '=certificate leaf[subject.OU] = "V9AUD2URP3"' \
        "$toolchain/usr/lib/swift-6.2/$platform/$span"
    mkdir -p "$out/$platform"
    cp "$toolchain/usr/lib/swift-6.2/$platform/$span" \
        "$toolchain/usr/lib/swift/$platform/libswiftCompatibility56.a" \
        "$toolchain/usr/lib/swift/$platform/libswiftCompatibilityPacks.a" "$out/$platform"
    chmod 644 "$out/$platform"/*
done
