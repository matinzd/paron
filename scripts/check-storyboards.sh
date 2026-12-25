#!/bin/sh
# Check in a simulator that the nibs of Paron put the views where the ones of ibtool do.
#
# It builds fixtures/HelloStoryboards, an app for iOS 16, and runs it three times on the
# given version of iOS: with the nibs of Paron, with the ones that ibtool wrote for iOS 16,
# and with the ones that ibtool wrote for iOS 17. The first two must give the same views.
# The third must not: it shows that the check can see a difference.
#
#   scripts/check-storyboards.sh 16.4
#
# It needs a Mac with Xcode and that simulator. For one that is not installed:
#   xcodebuild -downloadPlatform iOS -buildVersion 16.4
set -eu

version=${1:?usage: scripts/check-storyboards.sh <version of iOS>}
cd "$(dirname "$0")/.."
sources=fixtures/HelloStoryboards
samples=fixtures/StoryboardSample

# The runtime, and the first iPhone that it can be.
found=$(xcrun simctl list runtimes --json | python3 -c '
import json, sys
for runtime in json.load(sys.stdin)["runtimes"]:
    phones = [d["identifier"] for d in runtime.get("supportedDeviceTypes", [])
              if d["productFamily"] == "iPhone"]
    if runtime["name"] == "iOS " + sys.argv[1] and runtime["isAvailable"] and phones:
        print(phones[0], runtime["identifier"])
        break
' "$version")
if [ -z "$found" ]; then
    echo "error: the iOS $version simulator is not installed" >&2
    exit 1
fi

cargo build --release -p paron

work=$(mktemp -d)
device=
trap 'test -z "$device" || xcrun simctl delete "$device" || true; rm -rf "$work"' EXIT
trap 'exit 1' INT TERM

# The app itself comes from Apple's clang, so that only the nibs differ.
for nibs in paron iOS16 iOS17; do
    mkdir -p "$work/$nibs/HelloStoryboards.app"
    cp "$sources/Info.plist" "$work/$nibs/HelloStoryboards.app/"
    # Three different apps: the simulator can fail to start an app that replaced another one.
    plutil -replace CFBundleIdentifier -string "com.example.hello-storyboards.$nibs" \
        "$work/$nibs/HelloStoryboards.app/Info.plist"
done
xcrun --sdk iphonesimulator clang -target "$(uname -m)-apple-ios16.0-simulator" \
    -fobjc-arc -Wall -Werror -framework UIKit -framework Foundation \
    "$sources/main.m" -o "$work/HelloStoryboards"

# Every storyboard that ibtool compiled for iOS 16 too.
for compiled in "$samples"/compiled/iOS16/*.storyboardc; do
    name=$(basename "$compiled" .storyboardc)
    ./target/release/paron storyboard compile -in "$samples/$name.storyboard" \
        -out "$work/paron/HelloStoryboards.app/$name.storyboardc" \
        -minimum-deployment-target 16.0
    cp -R "$compiled" "$work/iOS16/HelloStoryboards.app/"
    cp -R "$samples/compiled/$name.storyboardc" "$work/iOS17/HelloStoryboards.app/"
done
for nibs in paron iOS16 iOS17; do
    cp "$work/HelloStoryboards" "$work/$nibs/HelloStoryboards.app/"
    codesign --force --sign - "$work/$nibs/HelloStoryboards.app"
done

echo "Starting ${found% *} with iOS $version"
# shellcheck disable=SC2086 # Two arguments.
device=$(xcrun simctl create paron-check-storyboards $found)
xcrun simctl bootstatus "$device" -b >/dev/null
for nibs in paron iOS16 iOS17; do
    bundle=com.example.hello-storyboards.$nibs
    xcrun simctl install "$device" "$work/$nibs/HelloStoryboards.app"
    # The app writes the views to a file itself, because `--console` can lose the end of the
    # output on a slow machine. It is here to wait for the app, and for the error of a crash.
    : >"$work/$nibs.txt"
    xcrun simctl launch --console "$device" "$bundle" "$work/$nibs.txt" \
        >"$work/$nibs.log" 2>&1 || true
    if ! grep -qx DONE "$work/$nibs.txt"; then
        echo "error: the app with the nibs for $nibs stopped early" >&2
        grep '^== ' "$work/$nibs.txt" | tail -n 1 >&2
        tail -n 20 "$work/$nibs.txt" >&2
        head -n 40 "$work/$nibs.log" >&2
        exit 1
    fi
done

if ! diff -u "$work/iOS16.txt" "$work/paron.txt"; then
    echo "error: the nibs of Paron (+) give other views than the ones of ibtool (-)" >&2
    exit 1
fi
if cmp -s "$work/iOS17.txt" "$work/paron.txt"; then
    echo "error: the nibs for iOS 17 give the same views, so this checks nothing" >&2
    exit 1
fi
echo "iOS $version: the nibs of Paron and ibtool give the same $(grep -c ' mask [0-9]' "$work/paron.txt") views"
