# shellcheck shell=sh
# Open an app in a simulator, for scripts/compare-with-xcode.sh and scripts/open-real-app.sh. They
# read this file into their shell.

# Take a picture when nothing moves any more, or after some time. It is an error when the app is not
# there any more. The app writes its errors to <picture>.txt.
open_app() { # <device> <folder of the app> <picture> <seconds that it must run, before the picture>
    bundle=$(plutil -extract CFBundleIdentifier raw "$2/Info.plist")
    xcrun simctl install "$1" "$2" || return
    pid=$(xcrun simctl launch --stderr="$3.txt" "$1" "$bundle") || return
    pid=${pid##*: }
    sleep "$4"
    rm -f "$3"
    # Something can move all the time. On a busy Mac, an app shows nothing at first, in some cases for more
    # than a minute.
    tries=0
    end=$(($(date +%s) + 180))
    while [ "$(date +%s)" -lt $end ]; do
        sleep 1
        xcrun simctl io "$1" screenshot "$3.new" >/dev/null 2>&1
        is_still=$(cmp -s "$3" "$3.new" && echo yes || true)
        mv "$3.new" "$3"
        tries=$((tries + 1))
        if [ -n "$is_still" ] || [ $tries -ge 10 ]; then
            target/release/inventory shows "$3" && break
        fi
    done
    rm -f "$3.new"
    kill -0 "$pid" || return
    # Another version can have the same identifier. An app that replaces another one can fail to start.
    xcrun simctl uninstall "$1" "$bundle"
}
