#!/bin/sh
# Take the source of the modules `Cxx` and `CxxStdlib` from the Swift project, in the version that
# Paron builds with. Run it when that version changes. A test on Linux compares the modules with the
# ones of the toolchain.
#
#   scripts/update-cxx-modules.sh
set -eu

cd "$(dirname "$0")/.."
version=$(sed -n 's/^version=\(.*\)-.*/\1/p' scripts/build-swift-build.sh)
out=$PWD/crates/paron/src/swift/cxx
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

git clone -q --depth 1 --filter blob:none --sparse --branch "swift-$version-RELEASE" \
    https://github.com/swiftlang/swift "$work"
git -C "$work" sparse-checkout set stdlib/public/Cxx
rm -rf "$out"/Cxx "$out"/CxxStdlib
mkdir -p "$out"/Cxx "$out"/CxxStdlib
cp "$work"/stdlib/public/Cxx/*.swift "$out/Cxx"
cp "$work"/stdlib/public/Cxx/std/*.swift "$work"/stdlib/public/Cxx/std/*.apinotes "$out/CxxStdlib"
cp "$work/LICENSE.txt" "$out"
