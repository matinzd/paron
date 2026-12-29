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

# What the example app gets.
app=../HelloIntentDefinition/HelloIntentDefinition/Base.lproj/Drinks.intentdefinition
xcrun intentbuilderc compile -input "$PWD/$app" -output "$folder/" -classPrefix ""
# The numbers of the intents are different each time.
sed '/<key>INIntentHash</,+1d' "$folder/Drinks.intentdefinition" >Drinks.plist
