#!/bin/sh
# Build one app with Xcode and with Paron. scripts/compare-with-xcode.sh starts this for each app, for a
# few of them at the same time.
#
#   scripts/build-to-compare.sh <folder for the results> <example, or real-apps/<name>>
set -eu

out=$1
example=$2
folder=fixtures/${example%:*}
file=$folder/$(basename "$folder")
name=$(basename "${example#*:}")
# The same folder for both tools, because a program can have its path in it.
build=$out/$name/build

configuration=Debug
rm -rf "${out:?}/$name"
mkdir -p "$out/$name"
paron=$PWD/target/release/paron
case $example in
real-apps/*)
    # Scripts of others run here. Only a Mac that GitHub throws away afterwards is for that.
    [ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || {
        echo "error: $example is an app of others, and is built only on the Macs of GitHub" >&2
        exit 1
    }
    # It says where the sources are, what to do before the build and how to build.
    folder=.
    repository=
    export REAL_APPS="$PWD/real-apps"
    . real-apps/steps.sh
    # shellcheck source=real-apps/Bark.sh
    . "./$example.sh"
    mkdir "$out/$name/source"
    cd "$out/$name/source"
    if [ -n "$repository" ]; then
        git init -q
        git fetch -q --depth 1 "$repository" "$commit"
        git checkout -q FETCH_HEAD
    fi
    (prepare) >"$out/$name/prepare.log" 2>&1 || {
        echo "error: the steps before the build of $name failed" >&2
        tail -n 40 "$out/$name/prepare.log" >&2
        exit 1
    }
    cd "$folder"
    ;;
*)
    if [ -d "$file.xcworkspace" ]; then
        arguments="-workspace $file.xcworkspace -scheme $name"
    else
        arguments="-project $file.xcodeproj -target $name"
    fi
    ;;
esac

build() { # <xcode or paron>
    tool=$1
    rm -rf "$build"
    # shellcheck disable=SC2086 # Several arguments, none with a space.
    set -- $arguments
    if [ "$tool" = paron ]; then
        set -- "$paron" xcodebuild "$@" --team TEAM123456
    else
        # Xcode takes a team from the keychain when none is named. It shares the compiled modules of
        # the SDK between the apps, as Paron does.
        set -- xcrun xcodebuild "$@" DEVELOPMENT_TEAM=TEAM123456 \
            MODULE_CACHE_DIR="$out/modules" SDK_EXPLICIT_MODULES_OUTPUT_PATH="$out/modules/explicit"
    fi
    case "$tool $arguments" in
    paron* | *" -scheme "*) set -- "$@" -derivedDataPath "$build" ;;
    # Xcode takes the option above only with a scheme.
    *) set -- "$@" SYMROOT="$build/Build/Products" OBJROOT="$build/Build/Intermediates.noindex" ;;
    esac
    case $example in
    # An app for a watch in it keeps its own SDK. The option below is for all targets.
    real-apps/*) set -- "$@" -destination "generic/platform=iOS Simulator" ;;
    *) set -- "$@" -sdk iphonesimulator ;;
    esac
    log=$out/$name/$tool.log
    # Without the two libraries that Xcode adds to a debug build for its previews, and without an
    # index for its editor.
    "$@" build -configuration "$configuration" ARCHS=arm64 ENABLE_DEBUG_DYLIB=NO \
        COMPILER_INDEX_STORE_ENABLE=NO >"$log" 2>&1 || {
        echo "error: the build of $name with $tool failed" >&2
        grep -E 'error:|warning:' "$log" | awk '!seen[$0]++' | head -n 100 >&2
        tail -n 40 "$log" >&2
        exit 1
    }
    mkdir "$out/$name/$tool"
    mv "$build/Build/Products/$configuration-iphonesimulator/$name.app" "$out/$name/$tool/"
}

build xcode
build paron
rm -rf "$build" "$out/$name/source"
echo "Built $name"
