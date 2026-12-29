#!/bin/sh
# Record what Xcode's intentbuilderc makes of each definition in fixtures/IntentDefinitions, on a Mac
# with Xcode. The tests compare the code that Paron writes with it.
#
#   scripts/record-intent-definitions.sh
#
# The comments and the empty lines of Xcode are left out.
set -eu

cd "$(dirname "$0")/../fixtures/IntentDefinitions"
folder=$(mktemp -d)
trap 'rm -r "$folder"' EXIT

# record <name of the definition> <folder> <options>...
record() {
    input=$PWD/$1.intentdefinition
    result=$2
    shift 2
    mkdir -p "$folder/$result" "$result"
    xcrun intentbuilderc generate -input "$input" -output "$folder/$result" \
        -language Swift -swiftVersion 5.0 "$@"
    find "$result" -name '*.swift' -delete
    for file in "$folder/$result"/*.swift; do
        sed -e '/\/\*!/,/\*\//d' -e '/^ *\/\//d' -e '/^ *$/d' "$file" >"$result/${file##*/}"
    done
}

for definition in *.intentdefinition; do
    name=${definition%.*}
    record "$name" "$name" -classPrefix "" -visibility public
done

# With a prefix for the classes, and only for the target itself.
record Names Names.internal -classPrefix ZZ -visibility project

# compile <definition> <class prefix> <result>
compile() {
    xcrun intentbuilderc compile -input "$PWD/$1" -output "$folder/" -classPrefix "$2"
    # Paron makes the numbers of the intents in another way.
    sed '/<key>INIntentHash</,+1d' "$folder/${1##*/}" >"$3"
}

# What the example app gets, also with a prefix for the classes.
app=../HelloIntentDefinition/HelloIntentDefinition/Base.lproj/Drinks.intentdefinition
compile "$app" "" Drinks.plist
compile "$app" ZZ Drinks.ZZ.plist
# An intent of the system.
compile System/Message.intentdefinition ZZ System/Message.plist
