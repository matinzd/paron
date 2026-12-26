#!/usr/bin/env bash
# Compile the Swift Build that Paron uses, for the processor of this computer.
#
#   scripts/build-swift-build.sh <folder for the archive>
#
# On a Mac, where only the tests of Paron need it, it makes the folder `swift-build` there and no
# archive.
#
# The archive has only what a build needs. SQLite is in the programs. The libraries of Swift come from
# the toolchain of the user: with a copy in the programs, Foundation loses a conversion that Swift
# Build needs (an array to NSArray), and the size is three times as much. See docs/SWIFT_BUILD.md.
#
# The version is the one of Swift Build and a number of ours, which goes up when a patch changes.
# For another Swift Build, change the commit and Package.resolved too.
set -euo pipefail

version=6.4.4-2
commit=d14e22d4e6e4032f7bf60cfe517d4536de127f11

mkdir -p "$1"
out=$(realpath "$1")
root=$(cd "$(dirname "$0")/.." && pwd)
parts=$root/docker/swift-build
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

git -c advice.detachedHead=false clone -q --depth 1 --branch "swift-${version%-*}-RELEASE" \
    https://github.com/swiftlang/swift-build "$work/source"
cd "$work/source"
if [ "$(git rev-parse HEAD)" != "$commit" ]; then
    echo "Swift Build ${version%-*} is not commit $commit" >&2
    exit 1
fi
git apply "$parts"/*.patch
cp "$parts/Package.resolved" .

if [ "$(uname)" = Darwin ]; then
    # Another Swift can be the first one on the PATH.
    PATH=$(dirname "$(xcrun --find swift)"):$PATH
fi
export LLBUILD_USE_EMBEDDED_SQLITE=1 LLBUILD_NO_TERMINFO=1
for product in SWBBuildServiceBundle swbuild; do
    swift build -c release --product "$product" --force-resolved-versions \
        -Xswiftc -gnone -Xlinker -s
done
made=$(swift build -c release --show-bin-path)

name=swift-build
mkdir "$work/$name"
cp -r "$made"/{swbuild,SWBBuildServiceBundle} "$made"/SwiftBuild_*.bundle "$work/$name"
# The licence of each part. The changes are here too, because the licence asks to name them.
mkdir "$work/$name/licenses"
cp LICENSE.txt "$work/$name/licenses/swift-build.txt"
cp "$parts"/*.patch "$work/$name/licenses"
for licence in .build/checkouts/*/LICENSE* .build/checkouts/swift-llbuild/thirdparty/*/LICENSE*; do
    cp "$licence" "$work/$name/licenses/$(basename "$(dirname "$licence")").txt"
done
cp .build/checkouts/swift-system/Sources/CSystem/include/LICENSE-liburing.txt \
    "$work/$name/licenses/liburing.txt"
echo "$version" > "$work/$name/VERSION"

if [ "$(uname)" = Darwin ]; then
    rm -rf "${out:?}/$name"
    mv "$work/$name" "$out"
    exit
fi

archive=$out/$name-$version-linux-$(uname -m).tar.xz
tar -C "$work" --sort=name --owner=0 --group=0 --numeric-owner --mtime=@0 -c "$name" | xz -T0 -9e > "$archive"
du -sh "$work/$name" | cut -f1
du -h "$archive"
