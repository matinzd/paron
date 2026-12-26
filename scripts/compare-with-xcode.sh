#!/bin/sh
# Build the example apps with Paron and with Xcode, open both in a simulator, and compare them.
#
#   scripts/compare-with-xcode.sh <folder for the results>
#
# Paron builds as on Linux: with its own Swift Build, whose folder is in PARON_SWIFT_BUILD, and with
# LLVM on the PATH. Only the Swift compiler and the macros are the ones of Xcode.
#
# The folder gets `report.html`, with the screens side by side and every difference. The differences
# that are known are in crates/inventory/known-differences.tsv, each with its reason. Another one is
# an error, and also one that is in the list and is not there any more.
#
# It needs a Mac with Xcode 27.2 and its simulator. docs/SWIFT_BUILD.md says how to make the rest.
set -eu

: "${PARON_SWIFT_BUILD:?the folder with the Swift Build of Paron}"
mkdir -p "${1:?usage: scripts/compare-with-xcode.sh <folder for the results>}"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."

# Each example in fixtures. One with a workspace is built by its scheme, which is after a colon when
# it has another name.
apps="
HelloAssets
HelloExtension
HelloFrameworks
HelloIOSObjC
HelloPods
HelloPods:HelloStaticPods
HelloRealistic
HelloResources
HelloStoryboard
HelloSwiftUI
HelloiOS
SwiftBuild/Binaries
SwiftBuild/Packages
SwiftBuild/TwoProjects
"

cargo build --release -p paron -p inventory
paron=$PWD/target/release/paron

device=$(xcrun simctl create paron-compare "iPhone 17")
trap 'xcrun simctl delete "$device" || true' EXIT
trap 'exit 1' INT TERM
# It starts while the apps are built.
xcrun simctl boot "$device"

build() { # <xcode or paron> <example>
    tool=$1
    folder=fixtures/${2%:*}
    file=$folder/$(basename "$folder")
    name=$(basename "${2#*:}")
    # The same folder for both, because a program can have its path in it.
    rm -rf "$out/build"
    if [ -d "$file.xcworkspace" ]; then
        set -- -workspace "$file.xcworkspace" -scheme "$name"
    else
        set -- -project "$file.xcodeproj" -target "$name"
    fi
    if [ "$tool" = paron ]; then
        set -- "$paron" xcodebuild "$@" --team TEAM123456
    else
        # Xcode takes a team from the keychain when none is named. It shares the compiled modules of
        # the SDK between the apps, as Paron does.
        set -- xcrun xcodebuild "$@" DEVELOPMENT_TEAM=TEAM123456 \
            MODULE_CACHE_DIR="$out/modules" SDK_EXPLICIT_MODULES_OUTPUT_PATH="$out/modules/explicit"
    fi
    if [ "$tool" = paron ] || [ -d "$file.xcworkspace" ]; then
        set -- "$@" -derivedDataPath "$out/build"
    else
        # Xcode takes the option above only with a scheme.
        set -- "$@" SYMROOT="$out/build/Build/Products" \
            OBJROOT="$out/build/Build/Intermediates.noindex"
    fi
    log=$out/$name/$tool.log
    # Without the two libraries that Xcode adds to a debug build for its previews, and without an
    # index for its editor.
    "$@" build -configuration Debug -sdk iphonesimulator ARCHS=arm64 ENABLE_DEBUG_DYLIB=NO \
        COMPILER_INDEX_STORE_ENABLE=NO >"$log" 2>&1 || {
        echo "error: the build of $name with $tool failed" >&2
        grep -E 'error:|warning:' "$log" >&2 || tail -n 40 "$log" >&2
        return 1
    }
    mv "$out/build/Build/Products/Debug-iphonesimulator/$name.app" "$out/$name/$tool/"
}

show() { # <xcode or paron> <name of the app>
    app=$out/$2/$1/$2.app
    bundle=$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")
    # The other version has the same identifier. An app that replaces another one can fail to start.
    xcrun simctl uninstall "$device" "$bundle"
    xcrun simctl install "$device" "$app"
    pid=$(xcrun simctl launch "$device" "$bundle" | sed 's/.*: //')
    # Until nothing moves any more.
    picture=$out/$2/$1.png
    rm -f "$picture"
    for _ in 1 2 3 4 5 6 7 8 9 10; do
        sleep 1
        xcrun simctl io "$device" screenshot "$picture.new" >/dev/null 2>&1
        if cmp -s "$picture" "$picture.new"; then
            break
        fi
        mv "$picture.new" "$picture"
    done
    rm -f "$picture.new"
    if ! kill -0 "$pid"; then
        echo "error: $2, built with $1, stopped" >&2
        return 1
    fi
    xcrun simctl terminate "$device" "$bundle"
}

names=
for example in $apps; do
    name=$(basename "${example#*:}")
    names="$names $name"
    rm -rf "${out:?}/$name"
    mkdir -p "$out/$name/xcode" "$out/$name/paron"
    echo "Building $name"
    build xcode "$example"
    build paron "$example"
done
rm -rf "$out/build" "$out/modules"

xcrun simctl bootstatus "$device" -b >/dev/null
xcrun simctl status_bar "$device" override --time 9:41 --batteryState charged --batteryLevel 100
for name in $names; do
    echo "Opening $name"
    show xcode "$name"
    show paron "$name"
done

# shellcheck disable=SC2086 # One argument for each app.
target/release/inventory compare "$out" $names
