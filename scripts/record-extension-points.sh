#!/bin/sh
# Record what the compiler and Apple's exutil make of the files in fixtures/ExtensionPoints, on a
# Mac with Xcode. The tests compare what Paron makes with this.
#
# `<name>.appexpt` has the extension points that the app has, and `<name>.plist` has the one that the
# extension is for. A file with a name that ends in `Errors` is wrong on purpose: for it, the message
# for each type is recorded.
set -eu
cd "$(dirname "$0")/../fixtures/ExtensionPoints"

sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
echo '["AppExtension", "ExtensionPointDefining"]' >"$work/protocols"
rm -f ./*.swiftconstvalues ./*.plist ./*.appexpt ./*.messages

# exutil <command> <values> <result>
exutil() {
    xcrun exutil "$1" --module-name App --sdk-root "$sdk" --xcode-version 27B52 \
        --platform-family iOS --deployment-target 27.0 --bundle-identifier com.example.app \
        --output "$3" "$2"
}

for file in *.swift; do
    source=${file%.swift}
    values=$source.swiftconstvalues
    xcrun swiftc -parse-as-library -target arm64-apple-ios27.0-simulator -sdk "$sdk" \
        -module-name App -suppress-warnings -wmo -emit-const-values \
        -Xfrontend -const-gather-protocols-file -Xfrontend "$work/protocols" \
        -c "$file" -o "$work/App.o"
    plutil -convert json -r -o "$values" "$work/App.swiftconstvalues"
    case $source in
    *Errors)
        # Apple's tool stops at the first mistake in a file.
        for type in $(jq -r '.[].typeName' "$values"); do
            jq --arg type "$type" 'map(select(.typeName == $type))' "$values" >"$work/type.swiftconstvalues"
            exutil generate-appextension-plist "$work/type.swiftconstvalues" "$work/out" 2>>"$source.messages" || true
            exutil extract-extension-points "$work/type.swiftconstvalues" "$work/out" 2>>"$source.messages" || true
        done
        ;;
    *)
        exutil generate-appextension-plist "$values" "$source.plist"
        exutil extract-extension-points "$values" "$source.appexpt"
        ;;
    esac
done
