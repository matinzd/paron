#!/bin/bash
# Record what PlistBuddy of a Mac answers to each line of fixtures/PlistBuddy/commands.txt, and the file
# that it writes. The tests compare the PlistBuddy of Paron with it.
#
#   scripts/record-plist-buddy.sh
#
# A line has the commands of one call, with ` | ` between them. In front of them, `[xml]` is the option
# `-x`, `[input]` gives the commands as the input, `[new]` is for a file that is not there, and another
# name is that of the file.
set -eu

cd "$(dirname "$0")/../fixtures/PlistBuddy"
fixtures=$PWD
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
export TZ=UTC

while IFS= read -r line; do
    echo "### $line"
    commands=$line file=app.plist arguments=() input=
    if [[ $line == '['* ]]; then
        commands=${line#*] }
        word=${line%%]*}
        case ${word#[} in
        xml) arguments=(-x) ;;
        input) input=yes ;;
        new) file=new.plist ;;
        *) file=${word#[} ;;
        esac
    fi
    cp "$fixtures"/*.{plist,strings,txt} "$work"
    cd "$work"
    rm -f new.plist
    lines=${commands// | /$'\n'}
    if [[ -n $input ]]; then
        run() { /usr/libexec/PlistBuddy "$file" <<<"$lines"; }
    else
        while IFS= read -r command; do arguments+=(-c "$command"); done <<<"$lines"
        run() { /usr/libexec/PlistBuddy "${arguments[@]}" "$file"; }
    fi
    status=0
    run >output 2>errors || status=$?
    cat output errors
    echo "exit $status"
    if [[ -f $file ]] && ! cmp -s "$file" "$fixtures/$file"; then cat "$file"; fi
    cd "$fixtures"
done <commands.txt >"$work/results"
mv "$work/results" results.txt
