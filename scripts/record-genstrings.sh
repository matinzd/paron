#!/bin/bash
# Record what genstrings of a Mac makes of the sources in fixtures/genstrings, for the options and files
# in each line of commands.txt. The tests compare the genstrings of Paron with it.
#
#   scripts/record-genstrings.sh
set -eu

cd "$(dirname "$0")/../fixtures/genstrings"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

while IFS= read -r line; do
    echo "### $line"
    rm -rf "$work/sources"
    cp -R . "$work/sources"
    status=0
    # The words of a line have no spaces in them.
    (cd "$work/sources" && genstrings $line 2>&1) || status=$?
    echo "exit $status"
    for file in "$work"/sources/*.strings; do
        [[ -f $file ]] || continue
        echo "== ${file##*/} $(head -c 2 "$file" | xxd -p)"
        iconv -f UTF-16 -t UTF-8 "$file"
    done
done <commands.txt >"$work/results"
mv "$work/results" results.txt
