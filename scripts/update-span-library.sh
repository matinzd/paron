#!/bin/sh
# Take the library with `Span` for an iOS before 26 from the Swift of swift.org for macOS, which is open
# source. Run it on a Mac when the version of Swift in the SDK changes. The files are from 6.4.2 now.
#
#   scripts/update-span-library.sh <swift-...-RELEASE.xctoolchain>
set -eu

toolchain=${1:?usage: scripts/update-span-library.sh <swift-...-RELEASE.xctoolchain>}
out=$(dirname "$0")/../crates/paron/src/swift/span
library=libswiftCompatibilitySpan.dylib
for platform in iphoneos iphonesimulator; do
    from=$toolchain/usr/lib/swift-6.2/$platform/$library
    # The Swift project signs with a team of its own, and not with the one of Xcode.
    codesign --verify --strict -R '=certificate leaf[subject.OU] = "V9AUD2URP3"' "$from"
    mkdir -p "$out/$platform"
    cp "$from" "$out/$platform/$library"
    chmod 644 "$out/$platform/$library"
done
