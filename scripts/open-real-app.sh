#!/bin/bash
# Open an app that scripts/build-real-app.sh built, in a new simulator.
#
#   scripts/open-real-app.sh <name> <folder with app.tar>
#
# The folder gets a picture of the first screen, `<name>.png`, and a file `starts`. It is an error when the
# app stops, or when it shows nothing. This runs only on the Macs of GitHub.
#
# When the folder has the app of Xcode too, in xcode.tar, both are opened three times, in turn. A screen
# can change from one start to the next without a fault, and only several pictures show that. Then the
# folder also gets `screen`, which says whether the screens are the same, and `report.html`, with the
# differences between the files of the two apps. None of these differences is an error here.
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
# Take the app out of an archive, as <folder for the tool>/<name>.app.
unpack() { # <archive> <paron or xcode>
    to=$apps/$name/$2
    mkdir -p "$to/all"
    tar -xf "$1" -C "$to/all"
    app=
    for each in "$to"/all/*.app; do
        # The products can also have an app for a watch, and a clip.
        if [ "$(value "$each" WKApplication)" = true ] || value "$each" NSAppClip >/dev/null; then continue; fi
        [ -z "$app" ] || {
            echo "error: $name has two apps: $(basename "$app") and $(basename "$each")" >&2
            exit 1
        }
        app=$each
    done
    mv "$app" "$to/$name.app"
    app=$to/$name.app
    program=$app/$(value "$app" CFBundleExecutable)
    # With Xcode's own build, this would test nothing of Paron. vtool has no name for the linker of LLVM.
    if [ "$2" = paron ] && ! xcrun vtool -show-build "$program" | grep -qx ' *tool 4'; then
        echo "error: the linker of LLVM did not make $name, so Paron did not build it" >&2
        exit 1
    fi
    [ $scenes = no ] || return 0
    oldest=$(xcrun vtool -show-build "$program" | awk '/minos/ { print $2; exit }')
    # 7 is the simulator of iOS.
    xcrun vtool -set-build-version 7 "$oldest" 26.0 -replace -output "$program" "$program"
    codesign -f -s - --preserve-metadata=entitlements,identifier "$app"
}

device=$(xcrun simctl create paron-real-app "iPhone 17")
trap 'xcrun simctl delete "$device" || true' EXIT
xcrun simctl bootstatus "$device" -b >/dev/null

unpack "$out/app.tar" paron

open() { # <paron or xcode> <number of the start>
    picture=$out/$1-$2.png
    open_app "$device" "$apps/$name/$1/$name.app" "$picture" 30 && return
    echo "error: $name, built with $1, stopped after its start" >&2
    cat "$picture.txt" >&2
    # The reason in the report of the crash, after a first line about the report, and where it was. When
    # `backboardd` crashes, which draws the screen, all apps stop.
    for report in ~/Library/Logs/DiagnosticReports/*.ips; do
        [ ! -f "$report" ] || tail -n +2 "$report" | jq -c --arg app "$(basename "$program")" \
            'select(.procName == $app or .procName == "backboardd") |
            .procName, .exception, .termination, .asi, [.threads[.faultingThread // 0]?.frames[:15][]?.symbol]' >&2
    done
    return 1
}
open paron 1
target/release/inventory shows "$out/paron-1.png"
touch "$out/starts"

# An app of Paron that stops here is an error, as at the first start. One of Xcode is not.
compare() {
    for number in 1 2 3; do
        for tool in xcode paron; do
            [ "$tool $number" != 'paron 1' ] || continue
            # An app can leave passwords there, also when it is removed.
            xcrun simctl keychain "$device" reset
            open "$tool" "$number" || {
                echo "the app of $tool stops" >"$out/screen"
                [ "$tool" = xcode ]
                return
            }
        done
    done
    target/release/inventory screens "$out"/xcode-[123].png -- "$out"/paron-[123].png >"$out/screen"
}
if [ -f "$out/xcode.tar" ]; then
    unpack "$out/xcode.tar" xcode
    compare
    cat "$out/screen"
    for tool in xcode paron; do
        [ ! -f "$out/$tool-1.png" ] || cp "$out/$tool-1.png" "$apps/$name/$tool.png"
    done
    # An error here says only that there are differences that are not in the list of known ones.
    target/release/inventory compare --some "$apps" "$name" >"$out/files.md" 2>&1 || true
    [ ! -f "$apps/report.html" ] || mv "$apps/report.html" "$out/"
elif [ -f "$out/xcode.error" ]; then
    echo "Xcode stops: $(cat "$out/xcode.error")" | tee "$out/screen"
fi
# Small enough for a page with all apps.
mv "$out/paron-1.png" "$out/$name.png"
sips --resampleHeight 960 "$out"/*.png >/dev/null
