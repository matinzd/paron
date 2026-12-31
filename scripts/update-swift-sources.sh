#!/bin/sh
# Take the source of the modules `Cxx` and `CxxStdlib` and of the macros of Foundation from the Swift
# project, in the version that Paron builds with. Run it when that version changes. A test on Linux
# compares the modules with the ones of the toolchain, and fails when this was not done.
#
#   scripts/update-swift-sources.sh
set -eu

cd "$(dirname "$0")/.."
version=$(sed -n 's/^version=\(.*\)-.*/\1/p' scripts/build-swift-build.sh)
swift=$PWD/crates/paron/src/swift
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# take <repository> <folder in it>
take() {
    git clone -q --depth 1 --filter blob:none --sparse --branch "swift-$version-RELEASE" \
        "https://github.com/swiftlang/$1" "$work/$1"
    git -C "$work/$1" sparse-checkout set "$2"
}

take swift stdlib/public/Cxx
from=$work/swift/stdlib/public/Cxx
out=$swift/cxx
rm -rf "$out"/Cxx "$out"/CxxStdlib
mkdir -p "$out"/Cxx "$out"/CxxStdlib
cp "$from"/*.swift "$out/Cxx"
cp "$from"/std/*.swift "$from"/std/*.apinotes "$out/CxxStdlib"
cp "$work/swift/LICENSE.txt" "$out"

# Without `FoundationMacros.swift`, which is only for a plugin that is a program.
take swift-foundation Sources/FoundationMacros
from=$work/swift-foundation/Sources/FoundationMacros
cp "$from"/PredicateMacro.swift "$from"/BundleMacro.swift "$swift/macros/FoundationMacros"
