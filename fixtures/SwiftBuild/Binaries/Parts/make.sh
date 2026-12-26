#!/bin/sh
# Make the XCFrameworks of this package again, on a Mac with Xcode, into an empty folder:
#
#   fixtures/SwiftBuild/Binaries/Parts/make.sh <folder>
#
# Each one is another kind: Motor is a dynamic framework, Cells a static library in C, Gears a static
# library in Swift, and Spring is Motor in a zip. The code for a device has no signature, as in many
# XCFrameworks that people publish.
set -eu
mkdir "$1" "$1/made"
cd "$1/made"

compile() { # <sdk> <target> <arguments>
    sdk=$1 target=$2
    shift 2
    xcrun --sdk "$sdk" clang -target "$target" -Os "$@"
}

framework() { # <name> <function> <number>
    echo "int $2(void) { return $3; }" >"$1.c"
    for place in device simulator; do
        folder=$place/$1.framework
        mkdir -p "$folder/Headers" "$folder/Modules"
        echo "int $2(void);" >"$folder/Headers/$1.h"
        printf 'framework module %s {\n  umbrella header "%s.h"\n  export *\n}\n' "$1" "$1" \
            >"$folder/Modules/module.modulemap"
        plutil -create xml1 "$folder/Info.plist"
        for pair in CFBundleExecutable="$1" CFBundleIdentifier="com.example.$1" \
            CFBundlePackageType=FMWK CFBundleShortVersionString=1.0 CFBundleVersion=1 \
            MinimumOSVersion=15.0; do
            plutil -insert "${pair%%=*}" -string "${pair#*=}" "$folder/Info.plist"
        done
    done
    set -- "$1" -dynamiclib "$1.c" -install_name "@rpath/$1.framework/$1"
    name=$1
    shift
    compile iphoneos arm64-apple-ios15.0 "$@" -Wl,-no_adhoc_codesign \
        -o "device/$name.framework/$name"
    compile iphonesimulator arm64-apple-ios15.0-simulator "$@" -arch arm64 -arch x86_64 \
        -o "simulator/$name.framework/$name"
}

framework Motor motor_speed 88
xcodebuild -create-xcframework -framework device/Motor.framework \
    -framework simulator/Motor.framework -output ../Motor.xcframework
framework Spring spring_length 7
xcodebuild -create-xcframework -framework device/Spring.framework \
    -framework simulator/Spring.framework -output Spring.xcframework
ditto -c -k --keepParent Spring.xcframework ../Spring.xcframework.zip

mkdir headers
echo 'int cells_count(void);' >headers/cells.h
printf 'module Cells {\n  header "cells.h"\n  export *\n}\n' >headers/module.modulemap
echo 'int cells_count(void) { return 12; }' >cells.c
cat >gears.swift <<'END'
public struct Gear: Sendable {
    public let teeth: Int
    public init(teeth: Int) { self.teeth = teeth }
    public func describe() -> String { "gear \(teeth)" }
}
END
static() { # <place> <sdk> <target> <name of the interface>
    mkdir -p "$1/cells" "$1/gears/Gears.swiftmodule"
    compile "$2" "$3" -c cells.c -o "$1/cells.o"
    libtool -static "$1/cells.o" -o "$1/cells/libCells.a"
    xcrun --sdk "$2" swiftc -target "$3" -module-name Gears -swift-version 6 -O -parse-as-library \
        -enable-library-evolution -emit-library -static gears.swift -o "$1/gears/libGears.a" \
        -emit-module-interface-path "$1/gears/Gears.swiftmodule/$4.swiftinterface"
}
static device iphoneos arm64-apple-ios15.0 arm64-apple-ios
static simulator iphonesimulator arm64-apple-ios15.0-simulator arm64-apple-ios-simulator
xcodebuild -create-xcframework -library device/cells/libCells.a -headers headers \
    -library simulator/cells/libCells.a -headers headers -output ../Cells.xcframework
xcodebuild -create-xcframework -library device/gears/libGears.a \
    -library simulator/gears/libGears.a -output ../Gears.xcframework
