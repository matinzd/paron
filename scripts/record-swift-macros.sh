#!/bin/sh
# Record what Apple's macros make of the files in fixtures/SwiftMacros, on a Mac with Xcode.
# The tests on Linux compare the macros in crates/paron/src/swift/macros with this.
#
# A file with a name that ends in `Errors` is wrong on purpose: for it, the messages of the
# macros are recorded, and not the code.
set -eu
cd "$(dirname "$0")/../fixtures/SwiftMacros"

# record <source> <iOS version> <name of the record>
record() {
    dump=$(xcrun --sdk iphonesimulator swiftc -target "arm64-apple-ios$2-simulator" \
        -parse-as-library -module-name m -package-name p -typecheck "$1.swift" \
        -Xfrontend -dump-macro-expansions 2>&1) || case $1 in
        *Errors) ;;
        *) echo "$dump" | grep 'error:' >&2; exit 1 ;;
    esac
    case $1 in
    *Errors)
        # The compiler has a message of its own for a macro that makes nothing.
        echo "$dump" | sed -n -e "s/^$1\.swift:\(.*\) (from macro '.*')\$/\1/p" \
            -e "s/^$1\.swift:\(.* error: expansion of macro .*\)/\1/p" | sort -n >"$3.messages"
        wc -l "$3.messages"
        ;;
    *)
        echo "$dump" |
            awk '/^@__swiftmacro_/ { on = 1; rules = 0 }
                 on { print }
                 /^------------------------------$/ && on { if (++rules == 2) on = 0 }' \
                >"$3.expansions"
        echo "$(grep -c '^@__swiftmacro_' "$3.expansions") $3.expansions"
        ;;
    esac
}

for source in *.swift; do
    name=${source%.swift}
    case $name in
    # Previews with arguments and the properties of an entity are new in iOS 26, and sections in
    # a query and some schemas of App Intents in iOS 27.
    Preview | Query* | EntityProperty* | Schema*) record "$name" 27.0 "$name" ;;
    # iOS 26 and later have another type for the values.
    Animatable)
        record "$name" 18.0 AnimatablePairs
        record "$name" 27.0 AnimatableValues
        ;;
    *) record "$name" 18.0 "$name" ;;
    esac
done
