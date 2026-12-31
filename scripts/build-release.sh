#!/usr/bin/env bash
# Make the download of a release of Paron, for the system and processor of this computer.
#
#   scripts/build-release.sh <folder for the archive> [archive of Swift Build]
#
# Linux needs the second one, which scripts/build-swift-build.sh makes. Its files go to the place where
# `paron` looks for them, so that one download has everything.
set -euo pipefail

mkdir -p "$1"
out=$(realpath "$1")
if [ "$(uname -s)" = Linux ]; then
    swift_build=$(realpath "${2:?Linux needs the archive of Swift Build}")
fi
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cargo build --release --locked -p paron

mkdir -p "$work"/paron/{bin,lib/paron/licenses}
cp target/release/paron "$work/paron/bin"
if [ "$(uname -s)" = Linux ]; then
    tar -C "$work/paron/lib/paron" -xf "$swift_build"
fi

# The licence of Paron, of the fonts for text in an SVG, of the modules for C++, the macros of Foundation and the libraries for an older iOS, of the division of complex numbers, of the crates and of the standard library of Rust. Swift Build has its own.
licenses=$work/paron/lib/paron/licenses
cp LICENSE "$licenses/paron.txt"
cp crates/vector/fonts/LICENSE_FOXIT "$licenses/foxit-fonts.txt"
cp crates/paron/src/swift/cxx/LICENSE.txt "$licenses/swift.txt"
cp crates/paron/src/swift/complex/LICENSE.txt "$licenses/compiler-rt.txt"
cargo vendor -q --locked "$work/vendor" > /dev/null
# For a crate without such a file, `cp` has only the folder, so it fails.
shopt -s nullglob
for crate in "$work"/vendor/*; do
    mkdir "$licenses/$(basename "$crate")"
    cp "$crate"/{LICENSE,UNLICENSE,COPYING,NOTICE}* "$licenses/$(basename "$crate")"
done
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$licenses/rust.html"

archive=$out/paron-$(uname -s)-$(uname -m).tar.xz
# Without the variable, tar on a Mac adds files with the attributes of macOS.
COPYFILE_DISABLE=1 XZ_OPT=-9 tar -C "$work" -cJf "$archive" paron
du -h "$archive"
