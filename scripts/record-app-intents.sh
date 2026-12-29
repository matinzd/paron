#!/bin/sh
# Record what the compiler and Apple's appintentsmetadataprocessor make of the files in
# fixtures/AppIntents, on a Mac with Xcode. The tests compare the description of App Intents that
# Paron writes with this.
#
# A file with a name that ends in `Errors` is wrong on purpose: for it, the messages are recorded,
# and not the description. The oldest iOS of the app is in the name of each record. A name with a `+`
# is another file of the same app, which has extensions of the types in the first one.
#
# Modules has a library and a framework with intents, and an app that uses both.
#
# fixtures/AppShortcuts has translations of the phrases in Shortcuts.swift, with mistakes. The answer
# of Apple's appshortcutstringsprocessor for each file and the texts that xcstringstool makes are
# next to them.
set -eu
cd "$(dirname "$0")/../fixtures/AppIntents"

sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
toolchain=$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
plutil -extract constValueProtocols json -o "$work/protocols" \
    "$toolchain/usr/share/swift/SwiftConstantValues/AppIntents.json"

# record <source> <oldest iOS>...
# `module`, `libraries` and `frameworks` are for Modules, where a file is a module that others use.
record() {
    source=$1
    shift
    out=$work/$source
    mkdir "$out"
    for it in $libraries; do echo "$work/$it/Metadata.appintents/extract.actionsdata"; done >"$out/libraries"
    for it in $frameworks; do echo "$work/$it/Metadata.appintents/extract.actionsdata"; done >"$out/frameworks"
    for file in "$source.swift" "$source"+*.swift; do
        [ -e "$file" ] || continue
        cp "$file" "$out"
        echo "$PWD/$file" >>"$out/sources"
        echo "$PWD/${file%.swift}.swiftconstvalues" >>"$out/values"
    done
    # The names of the files in the result are the ones of this command.
    (
        cd "$out"
        xcrun swiftc -parse-as-library -target "arm64-apple-ios$1$simulator" -sdk "$sdk" \
            -module-name "$module" -suppress-warnings -emit-const-values \
            -emit-module -emit-module-path "$module.swiftmodule" -I ../Library -I ../Framework \
            -Xfrontend -const-gather-protocols-file -Xfrontend "$work/protocols" -c ./*.swift
    )
    for file in "$out"/*.swiftconstvalues; do
        plutil -convert json -o "$(basename "$file")" "$file"
    done
    for minimum; do
        # This variable gives the sets in the result the same order each time.
        SWIFT_DETERMINISTIC_HASHING=1 xcrun appintentsmetadataprocessor --output "$out" \
            --toolchain-dir "$toolchain" --module-name "$module" --sdk-root "$sdk" --xcode-version 27B52 \
            --platform-family iOS --deployment-target "$minimum" \
            --target-triple "arm64-apple-ios$minimum$simulator" \
            --source-file-list "$out/sources" --swift-const-vals-list "$out/values" \
            --static-metadata-file-list "$out/libraries" --metadata-file-list "$out/frameworks" \
            --compile-time-extraction --deployment-aware-processing \
            --no-app-shortcuts-localization --force >"$out/log" 2>&1 || true
        case $source in
        *Errors) sed -n "s|^$PWD/||; /^error: At least one/d; /^$source.*error: /p; /^error: /p" "$out/log" | LC_ALL=C sort >"$source.$minimum.messages" ;;
        *)
            plutil -convert json -r -o "$source.$minimum.actionsdata" \
                "$out/Metadata.appintents/extract.actionsdata"
            package=$out/Metadata.appintents/extract.packagedata
            [ ! -e "$package" ] || jq -S . "$package" >"$source.packagedata"
            ;;
        esac
    done
    echo "$source"
}

module=m
simulator=-simulator
libraries=
frameworks=
rm -f ./*.swiftconstvalues ./*.actionsdata ./*.messages
# Units.swift has a parameter for each unit of measurement in the public interface of App Intents.
# Apple's tool crashes with `unit: .pounds`, but not with `defaultUnit: .pounds`.
interface=$sdk/System/Library/Frameworks/AppIntents.framework/Modules/AppIntents.swiftmodule/arm64-apple-ios-simulator.swiftinterface
sed -n 's/^extension .*IntentParameter where Value.ValueType == .*Measurement<Foundation::Unit\(.*\)> {$/\1/p' \
    "$interface" | LC_ALL=C sort -u >"$work/kinds"
{
    echo "// Every unit of measurement that Apple's tool knows. scripts/record-app-intents.sh makes this file."
    echo 'import AppIntents'
    awk 'NR == FNR { kinds[$1]; next }
        /^  public enum / && $3 in kinds { kind = $3
            print "\nstruct Of" kind ": AppIntent {"
            print "    static let title: LocalizedStringResource = \"" kind "\"" }
        kind && $1 == "case" {
            print "    @Parameter(title: \"" $2 "\", defaultUnit: ." $2 ") var " $2 ": Measurement<Unit" kind ">" }
        /^  }/ && kind { kind = ""
            print "    func perform() async throws -> some IntentResult { .result() }\n}" }' \
        "$work/kinds" "$interface"
} >Units.swift
record BuilderErrors 18.0 &
record ColorErrors 18.0 &
record ContentTypes 27.0 &
record CountErrors 18.0 &
record Entities 17.0 &
record EntityErrors 17.0 &
record Enums 17.0 &
record Errors 17.0 &
record Extensions 17.0 &
record Intents 17.0 &
record Measurements 27.0 &
record ModeErrors 26.0 &
record Modes 26.0 &
record Names 18.0 &
record NewEntities 26.0 &
record NewValues 27.0 &
record OptionErrors 18.0 &
record Parameters 17.0 &
record PhraseErrors 18.0 &
record ProviderErrors 18.0 &
record Queries 17.0 &
record SchemaErrors 18.0 17.0 &
record SchemaPartErrors 18.0 17.0 &
record SchemaRuleErrors 18.0 17.0 &
record SchemaTypeErrors 27.0 &
record SchemaTitles 18.0 &
record Schemas 18.0 17.0 &
record ShortcutErrors 18.0 &
record ShortcutList 18.0 &
record Shortcuts 18.0 &
record Summaries 17.0 &
record System 17.0 18.0 &
record SystemErrors 18.0 &
record TargetErrors 27.0 &
record Targets 27.0 &
record UnionErrors 27.0 &
record Unions 27.0 &
record Units 17.0 &
record Unsupported 27.0 &
record UnsupportedUnions 27.0 &
record ValueErrors 27.0 &
record Values 18.0 &
record ValueQueries 27.0 26.0 &
(
    # The module VisualIntelligence is not in the SDK of the simulator.
    sdk=$(xcrun --sdk iphoneos --show-sdk-path)
    simulator=
    record CameraQueries 26.0
    record CameraErrors 26.0
    record CameraTypeErrors 26.0
) &
# Apple's tool has another rule below 16.0, from 17.2 on, and with a third number.
record Versions 16.0 15.6 15.6.1 16.6.1 17.0 17.1 17.4 17.10 26.0 &
wait

# The names are in the order of the code, and the identifiers of the record follow it.
list=../../crates/paron/src/app_intents/content_types.txt
cat >"$work/kinds.swift" <<'EOF'
import UniformTypeIdentifiers
let kinds: [(String, UTType)] = [
    ("audio", .audio), ("image", .image), ("item", .item), ("movie", .movie),
]
while let line = readLine() {
    let type = UTType(line.split(separator: " ")[1].description)!
    let its = kinds.filter { type.conforms(to: $0.1) }.map(\.0)
    print(line, its.isEmpty ? "-" : its.joined(separator: ","))
}
EOF
sed -n 's/^        \.\([A-Za-z0-9]*\),$/\1/p' ContentTypes.swift >"$work/content-types"
{
    echo '# The content types with a name in Swift: the name, the identifier, the number that Apple'"'"'s'
    echo '# tool gives it, and the general kinds that it is one of. Made by scripts/record-app-intents.sh.'
    jq -r '.entities.Everything.systemProtocolMetadataV2[1].persistentFileIdentifiableEntity
        .supportedContentTypes[] | "\(.identifier) \(.constantIndex)"' \
        ContentTypes.27.0.actionsdata | paste -d ' ' "$work/content-types" - |
        xcrun --sdk macosx swift "$work/kinds.swift"
} >"$list"
# A new Xcode can have more of them. Add these to ContentTypes.swift if Apple's tool knows them.
sed -n 's/^ *public static var \([A-Za-z0-9]*\): .*UTType {$/\1/p' \
    "$sdk/usr/lib/swift/UniformTypeIdentifiers.swiftmodule/arm64-apple-ios-simulator.swiftinterface" |
    grep -vxF -f "$work/content-types" | sed 's/^/Not in ContentTypes.swift: /'

{
    echo '# The units of measurement: the kind, the number that Apple'"'"'s tool gives the kind, the name in'
    echo '# Swift, and the symbol. Made by scripts/record-app-intents.sh.'
    jq -r '.actions | to_entries[] | .key[2:] as $kind | .value.parameters[] |
        (.typeSpecificMetadata | . as $all |
            index("LNValueTypeMetadataKeyMeasurementDefaultUnitSymbol") as $at |
            $all[$at + 1].string.wrapper) as $symbol |
        "\($kind) \(.valueType.measurement.wrapper.unitType) \(.name) \($symbol)"' \
        Units.17.0.actionsdata
} >../../crates/paron/src/app_intents/units.txt

cd Modules
rm -f ./*.swiftconstvalues ./*.actionsdata ./*.messages ./*.packagedata
module=Library
record Library 17.0
libraries=Library
module=Framework
record Framework 17.0
module=App
frameworks=Framework
record App 17.0
record NameErrors 17.0
record PackageErrors 17.0
record SharedSchemaErrors 17.0

cd ../../AppShortcuts
# A phrase of the code is wrong too, and two App Shortcuts have the same one. Apple's tool for the
# description only finds the first of these without translations.
jq '.autoShortcuts[0].phraseTemplates += [{ "alternatives": [], "key": "Without a name" }]
    | .autoShortcuts[-1].phraseTemplates += .autoShortcuts[4].phraseTemplates' \
    ../AppIntents/Shortcuts.18.0.actionsdata >extract.actionsdata
for file in AppShortcuts.strings AppShortcuts.xcstrings; do
    # It ends with an error for a mistake.
    xcrun appshortcutstringsprocessor --source-file "$PWD/$file" --input-data-path "$PWD" \
        --platform-family iOS --deployment-target 18.0 >"$work/answer" 2>"$work/log" || true
    # The folder is another one on each computer, and the order changes from run to run.
    jq 'map(.path |= sub(".*/"; "")) | sort_by(.key, .line)' "$work/answer" >"$file.json"
done
rm -rf ./*.lproj
xcrun xcstringstool compile AppShortcuts.xcstrings --output-directory . 2>warnings.txt
