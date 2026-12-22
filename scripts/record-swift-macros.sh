#!/bin/sh
# Record what Apple's macros make of the files in fixtures/SwiftMacros, on a Mac with Xcode.
# The tests on Linux compare the macros in crates/xcp/src/swift/macros with this.
set -eu
cd "$(dirname "$0")/../fixtures/SwiftMacros"
for source in *.swift; do
    xcrun --sdk iphonesimulator swiftc -target arm64-apple-ios18.0-simulator \
        -parse-as-library -module-name m -package-name p -typecheck "$source" \
        -Xfrontend -dump-macro-expansions 2>&1 |
        awk '/^@__swiftmacro_/ { on = 1; rules = 0 }
             on { print }
             /^------------------------------$/ && on { if (++rules == 2) on = 0 }' \
            >"${source%.swift}.expansions"
    grep -c '^@__swiftmacro_' "${source%.swift}.expansions"
done
