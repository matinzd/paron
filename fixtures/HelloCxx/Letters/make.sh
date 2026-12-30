#!/bin/sh
# Make Letters.xcframework again with Apple's clang, on a Mac with Xcode. The app shows that code from
# another clang works with it.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/headers"
cp Letters.hpp "$work/headers"
printf 'module Letters {\n  header "Letters.hpp"\n  requires cplusplus20\n}\n' >"$work/headers/module.modulemap"
set --
for pair in iphoneos:arm64-apple-ios17.0 iphonesimulator:arm64-apple-ios17.0-simulator; do
    sdk=${pair%%:*}
    mkdir "$work/$sdk"
    xcrun --sdk "$sdk" clang++ -std=c++20 -target "${pair#*:}" -Os -c Letters.cpp -o "$work/$sdk/Letters.o"
    xcrun libtool -static "$work/$sdk/Letters.o" -o "$work/$sdk/libLetters.a"
    set -- "$@" -library "$work/$sdk/libLetters.a" -headers "$work/headers"
done
rm -rf Letters.xcframework
xcodebuild -create-xcframework "$@" -output Letters.xcframework
