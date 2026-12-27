#!/bin/sh
# Build one example app with Xcode and with Paron. scripts/compare-with-xcode.sh starts this for each
# app, for a few of them at the same time.
#
#   scripts/build-to-compare.sh <folder for the results> <example>
set -eu

out=$1
example=$2
folder=fixtures/${example%:*}
file=$folder/$(basename "$folder")
name=$(basename "${example#*:}")
# The same folder for both tools, because a program can have its path in it.
build=$out/$name/build

build() { # <xcode or paron>
    tool=$1
    rm -rf "$build"
    if [ -d "$file.xcworkspace" ]; then
        set -- -workspace "$file.xcworkspace" -scheme "$name"
    else
        set -- -project "$file.xcodeproj" -target "$name"
    fi
    if [ "$tool" = paron ]; then
        set -- target/release/paron xcodebuild "$@" --team TEAM123456
    else
        # Xcode takes a team from the keychain when none is named. It shares the compiled modules of
        # the SDK between the apps, as Paron does.
        set -- xcrun xcodebuild "$@" DEVELOPMENT_TEAM=TEAM123456 \
            MODULE_CACHE_DIR="$out/modules" SDK_EXPLICIT_MODULES_OUTPUT_PATH="$out/modules/explicit"
    fi
    if [ "$tool" = paron ] || [ -d "$file.xcworkspace" ]; then
        set -- "$@" -derivedDataPath "$build"
    else
        # Xcode takes the option above only with a scheme.
        set -- "$@" SYMROOT="$build/Build/Products" OBJROOT="$build/Build/Intermediates.noindex"
    fi
    log=$out/$name/$tool.log
    # Without the two libraries that Xcode adds to a debug build for its previews, and without an
    # index for its editor.
    "$@" build -configuration Debug -sdk iphonesimulator ARCHS=arm64 ENABLE_DEBUG_DYLIB=NO \
        COMPILER_INDEX_STORE_ENABLE=NO >"$log" 2>&1 || {
        echo "error: the build of $name with $tool failed" >&2
        grep -E 'error:|warning:' "$log" >&2 || tail -n 40 "$log" >&2
        exit 1
    }
    mkdir "$out/$name/$tool"
    mv "$build/Build/Products/Debug-iphonesimulator/$name.app" "$out/$name/$tool/"
}

rm -rf "${out:?}/$name"
mkdir -p "$out/$name"
build xcode
build paron
rm -rf "$build"
echo "Built $name"
