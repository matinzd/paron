#!/bin/sh
# Check in a simulator that the nibs of Paron put the views where the ones of ibtool do.
#
# ibtool writes other nibs for an app that supports iOS 16 than for one that needs iOS 17.
# So this builds fixtures/HelloStoryboards four times, with the nibs of Paron and with the
# ones of ibtool, for iOS 16 and for iOS 17, and runs them on the given version of iOS.
# Paron and ibtool must give the same views. The nibs for iOS 16 and for iOS 17 must not:
# it shows that the check can see a difference.
#
#   scripts/check-storyboards.sh 27.2
#
# It needs a Mac with Xcode and that simulator. For one that is not installed:
#   xcodebuild -downloadPlatform iOS -buildVersion 16.4
set -eu

version=${1:?usage: scripts/check-storyboards.sh <version of iOS>}
cd "$(dirname "$0")/.."
sources=fixtures/HelloStoryboards
samples=fixtures/StoryboardSample
all="paron16 ibtool16 paron17 ibtool17"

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
for nibs in $all; do
    mkdir -p "$work/$nibs/HelloStoryboards.app"
    cp "$sources/Info.plist" "$work/$nibs/HelloStoryboards.app/"
    # Different apps: the simulator can fail to start an app that replaced another one.
    plutil -replace CFBundleIdentifier -string "com.example.hello-storyboards.$nibs" \
        "$work/$nibs/HelloStoryboards.app/Info.plist"
done
xcrun --sdk iphonesimulator clang -target "$(uname -m)-apple-ios16.0-simulator" \
    -fobjc-arc -Wall -Werror -framework UIKit -framework Foundation \
    -framework ARKit -framework AVKit -framework GLKit -framework MapKit -framework MetalKit -framework SceneKit \
    -framework SpriteKit -framework WebKit \
    "$sources/main.m" -o "$work/HelloStoryboards"

# Every storyboard that ibtool compiled for iOS 16 too.
for compiled in "$samples"/compiled/iOS16/*.storyboardc; do
    name=$(basename "$compiled" .storyboardc)
    for target in 16 17; do
        ./target/release/paron storyboard compile -in "$samples/$name.storyboard" \
            -out "$work/paron$target/HelloStoryboards.app/$name.storyboardc" \
            -minimum-deployment-target "$target.0"
    done
    cp -R "$compiled" "$work/ibtool16/HelloStoryboards.app/"
    cp -R "$samples/compiled/$name.storyboardc" "$work/ibtool17/HelloStoryboards.app/"
done
# And the xibs that the app can load.
for name in Objects Controllers Details; do
    for target in 16 17; do
        ./target/release/paron storyboard compile -in "$samples/$name.xib" \
            -out "$work/xib$target" -minimum-deployment-target "$target.0"
        cp "$work/xib$target/$name.nib" "$work/paron$target/HelloStoryboards.app/"
    done
    cp "$samples/compiled/iOS16/$name.nib" "$work/ibtool16/HelloStoryboards.app/"
    cp "$samples/compiled/$name.nib" "$work/ibtool17/HelloStoryboards.app/"
done
for nibs in $all; do
    cp "$work/HelloStoryboards" "$work/$nibs/HelloStoryboards.app/"
    codesign --force --sign - "$work/$nibs/HelloStoryboards.app"
done

echo "Starting ${found% *} with iOS $version"
# shellcheck disable=SC2086 # Two arguments.
device=$(xcrun simctl create paron-check-storyboards $found)
xcrun simctl bootstatus "$device" -b >/dev/null
for nibs in $all; do
    bundle=com.example.hello-storyboards.$nibs
    xcrun simctl install "$device" "$work/$nibs/HelloStoryboards.app"
    # The app writes the views to a file itself, because `--console` can lose the end of the
    # output on a slow machine. It is here to wait for the app, and for the error of a crash.
    : >"$work/$nibs.txt"
    xcrun simctl launch --console "$device" "$bundle" "$work/$nibs.txt" \
        >"$work/$nibs.log" 2>&1 || true
    if ! grep -qx DONE "$work/$nibs.txt"; then
        echo "error: the app with the nibs of $nibs stopped early" >&2
        grep '^== ' "$work/$nibs.txt" | tail -n 1 >&2
        tail -n 20 "$work/$nibs.txt" >&2
        head -n 40 "$work/$nibs.log" >&2
        exit 1
    fi
done

for target in 16 17; do
    if ! diff -u "$work/ibtool$target.txt" "$work/paron$target.txt"; then
        echo "error: for iOS $target, the nibs of Paron (+) give other views than the ones of ibtool (-)" >&2
        exit 1
    fi
done
if cmp -s "$work/ibtool16.txt" "$work/ibtool17.txt"; then
    echo "error: the nibs for iOS 16 and iOS 17 give the same views, so this checks nothing" >&2
    exit 1
fi
views=$(cat "$work/paron16.txt" "$work/paron17.txt" | grep -c ' mask [0-9]')
echo "iOS $version: the nibs of Paron and ibtool give the same $views views"
