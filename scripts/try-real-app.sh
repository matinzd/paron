#!/bin/bash
# Build one app of the folder real-apps with Paron on a Mac of GitHub, and open it in the simulator.
#
#   scripts/try-real-app.sh <name> <folder for the results>
#
# The folder gets the logs, the picture of the first screen, and `result.tsv` as scripts/check-real-apps.sh
# reads it. An app that stops as real-apps/expected.tsv says is no error.
set -eu

name=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
cd "$(dirname "$0")/.."
# The packages of some apps install a gem, which the Ruby of macOS in /usr/bin refuses.
ruby=$(dirname "$(command -v ruby)")
# shellcheck source=scripts/tools-of-linux.sh
. scripts/tools-of-linux.sh
PATH="$PWD/target/release:$ruby:$PATH"
export PATH

start=$SECONDS
error=$(scripts/build-real-app.sh "$name" "$out" </dev/null 2>&1) && result=builds || result=stops
error=$(tail -n 1 <<<"$error" | tr '\t' ' ' | cut -c1-300)
printf '%s\t%s\t%s\t%s\n' "$name" "$result" $((SECONDS - start)) "$error" | tee "$out/result.tsv"
status=0
scripts/check-real-apps.sh "$out/result.tsv" || status=1
[ "$result" = stops ] || scripts/open-real-app.sh "$name" "$out" || status=1
exit $status
