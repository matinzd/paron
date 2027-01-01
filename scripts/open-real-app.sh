#!/bin/bash
# Open an app that scripts/build-real-app.sh built, in a new simulator.
#
#   scripts/open-real-app.sh <name> <folder with app.tar>
#
# The folder gets a picture of the first screen, `<name>.png`, and a file `starts`. It is an error when the
# app stops, or when it shows nothing. This runs only on the Macs of GitHub.
set -eu

name=$1
out=$(cd "$2" && pwd)
cd "$(dirname "$0")/.."
# Whether the app uses scenes. iOS 27 stops one without them, when it is built with the SDK of iOS 27.
scenes=yes
# shellcheck source=real-apps/steps.sh
. real-apps/steps.sh
on_a_mac_of_github "$name"
# shellcheck source=real-apps/Bark.sh
. "real-apps/$name.sh"
# shellcheck source=scripts/open-app.sh
. scripts/open-app.sh

value() { # <app> <key>
    plutil -extract "$2" raw "$1/Info.plist" 2>/dev/null
}

apps=$(mktemp -d)
tar -xf "$out/app.tar" -C "$apps"
app=
for each in "$apps"/*.app; do
    # The products can also have an app for a watch, and a clip.
    if [ "$(value "$each" WKApplication)" = true ] || value "$each" NSAppClip >/dev/null; then continue; fi
    [ -z "$app" ] || {
        echo "error: $name has two apps: $(basename "$app") and $(basename "$each")" >&2
        exit 1
    }
    app=$each
done

# With Xcode's own build, this would test nothing of Paron. vtool has no name for the linker of LLVM.
program=$app/$(value "$app" CFBundleExecutable)
xcrun vtool -show-build "$program" | grep -qx ' *tool 4' || {
    echo "error: the linker of LLVM did not make $name, so Paron did not build it" >&2
    exit 1
}

if [ $scenes = no ]; then
    oldest=$(xcrun vtool -show-build "$program" | awk '/minos/ { print $2; exit }')
    # 7 is the simulator of iOS.
    xcrun vtool -set-build-version 7 "$oldest" 26.0 -replace -output "$program" "$program"
    codesign -f -s - --preserve-metadata=entitlements,identifier "$app"
fi

device=$(xcrun simctl create paron-real-app "iPhone 17")
trap 'xcrun simctl delete "$device" || true' EXIT
xcrun simctl bootstatus "$device" -b >/dev/null
open_app "$device" "$app" "$out/$name.png" 30 || {
    echo "error: $name stopped after its start" >&2
    cat "$out/$name.png.txt" >&2
    # The reason in the report of the crash, after a first line about the report, and where it was. When
    # `backboardd` crashes, which draws the screen, all apps stop.
    for report in ~/Library/Logs/DiagnosticReports/*.ips; do
        [ ! -f "$report" ] || tail -n +2 "$report" | jq -c --arg app "$(basename "$program")" \
            'select(.procName == $app or .procName == "backboardd") |
            .procName, .exception, .termination, .asi, [.threads[.faultingThread // 0]?.frames[:15][]?.symbol]' >&2
    done
    exit 1
}
target/release/inventory shows "$out/$name.png"
# Small enough for a page with all apps.
sips --resampleHeight 960 "$out/$name.png" >/dev/null
touch "$out/starts"
