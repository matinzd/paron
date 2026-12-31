#!/bin/sh
# Build the example apps with Paron and with Xcode, open both in a simulator, and compare them.
#
#   scripts/compare-with-xcode.sh <folder for the results> [real-apps/<name>...]
#
# With names, it takes these apps of others from the folder real-apps in place of the examples. It
# downloads their sources and runs their scripts, so that works only on the Macs of GitHub.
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
mkdir -p "${1:?usage: scripts/compare-with-xcode.sh <folder for the results> [real-apps/<name>...]}"
out=$(cd "$1" && pwd)
shift
cd "$(dirname "$0")/.."

# Each example in fixtures. One with a workspace is built by its scheme, which is after a colon when
# it has another name.
apps="
HelloAssets
HelloCoreData
HelloCxx
HelloExtension
HelloExtensionKit
HelloFrameworks
HelloIOSObjC
HelloIntentDefinition
HelloIntents
HelloPods
HelloPods:HelloStaticPods
HelloRealistic
HelloResources
HelloStickers
HelloStoryboard
HelloSwiftUI
HelloiOS
SwiftBuild/Binaries
SwiftBuild/Packages
SwiftBuild/TwoProjects
"
some=
[ $# = 0 ] || { apps=$*; some=--some; }

cargo build --release -p paron -p inventory

device=$(xcrun simctl create paron-compare "iPhone 17")
trap 'xcrun simctl delete "$device" || true' EXIT
trap 'exit 1' INT TERM
# It starts while the apps are built.
xcrun simctl boot "$device"

show() { # <xcode or paron> <name of the app>
    app=$out/$2/$1/$2.app
    bundle=$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")
    xcrun simctl install "$device" "$app"
    pid=$(xcrun simctl launch "$device" "$bundle" | sed 's/.*: //')
    # Until nothing moves any more. On a busy Mac, an app shows nothing at first.
    picture=$out/$2/$1.png
    rm -f "$picture"
    for _ in 1 2 3 4 5 6 7 8 9 10; do
        sleep 1
        xcrun simctl io "$device" screenshot "$picture.new" >/dev/null 2>&1
        if cmp -s "$picture" "$picture.new" && target/release/inventory shows "$picture"; then
            break
        fi
        mv "$picture.new" "$picture"
    done
    rm -f "$picture.new"
    if ! kill -0 "$pid"; then
        echo "error: $2, built with $1, stopped" >&2
        return 1
    fi
    # The other version has the same identifier. An app that replaces another one can fail to start.
    xcrun simctl uninstall "$device" "$bundle"
}

# One build seldom keeps all cores busy. Three at a time were the fastest on the Macs of GitHub, which
# have three cores.
# shellcheck disable=SC2086 # One argument for each app.
# With 255, xargs starts no other build after an error.
printf '%s\n' $apps | xargs -n 1 -P 3 sh -c 'scripts/build-to-compare.sh "$@" || exit 255' sh "$out"
rm -rf "$out/modules"
names=$(for example in $apps; do basename "${example#*:}"; done)

xcrun simctl bootstatus "$device" -b >/dev/null
xcrun simctl status_bar "$device" override --time 9:41 --batteryState charged --batteryLevel 100
for name in $names; do
    echo "Opening $name"
    show xcode "$name"
    show paron "$name"
done

# shellcheck disable=SC2086 # One argument for each app.
target/release/inventory compare $some "$out" $names
