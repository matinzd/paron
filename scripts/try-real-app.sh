#!/bin/bash
# Build one app of the folder real-apps with Paron on a Mac of GitHub, and open it in the simulator.
#
#   scripts/try-real-app.sh <name> <folder for the results> [<folder with Linux>]
#
# With the folder of scripts/build-real-app-image.sh, it builds the app in Linux on that Mac.
#
# With WITH_XCODE=true in the environment, Xcode builds the app too, and the first screens are compared.
#
# The folder gets the logs, the picture of the first screen, and `result.tsv` as scripts/check-real-apps.sh
# reads it. An app that stops as real-apps/expected.tsv says is no error.
set -eu

name=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
linux=${3:+$(cd "$3" && pwd)}
cd "$(dirname "$0")/.."
name=$name awk -F '\t' '!/^#/ && $1 == ENVIRON["name"] { found = 1 } END { exit !found }' real-apps/expected.tsv || {
    echo "error: real-apps/expected.tsv has no app with the name $name" >&2
    exit 1
}
# The packages of some apps install a gem, which the Ruby of macOS in /usr/bin refuses.
ruby=$(dirname "$(command -v ruby)")
# shellcheck source=scripts/tools-of-linux.sh
. scripts/tools-of-linux.sh
PATH="$PWD/target/release:$ruby:$PATH"
export PATH

xcode=
[ "${WITH_XCODE:-}" != true ] || xcode=xcode
if [ -n "$linux" ]; then
    scripts/build-real-app-in-linux.sh "$name" "$out" "$linux"
    if [ -n "$xcode" ]; then
        # The steps before the build of Xcode write a log with the same name.
        [ ! -f "$out/prepare.log" ] || mv "$out/prepare.log" "$out/prepare-linux.log"
        # As a fault of Xcode, one in these steps does not stop the app from Linux.
        error=$(scripts/build-real-app.sh "$name" "$out" xcode </dev/null 2>&1) ||
            tail -n 1 <<<"$error" | cut -c1-300 >"$out/xcode.error"
    fi
else
    start=$SECONDS
    error=$(scripts/build-real-app.sh "$name" "$out" paron $xcode </dev/null 2>&1) && result=builds || result=stops
    error=$(tail -n 1 <<<"$error" | tr '\t' ' ' | cut -c1-300)
    printf '%s\t%s\t%s\t%s\n' "$name" "$result" $((SECONDS - start)) "$error" | tee "$out/result.tsv"
fi
status=0
scripts/check-real-apps.sh "$out/result.tsv" || status=1
[ ! -f "$out/app.tar" ] || scripts/open-real-app.sh "$name" "$out" || status=1
exit $status
