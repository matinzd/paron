#!/bin/bash
# Build one app of the folder real-apps with Paron.
#
#   scripts/build-real-app.sh <name> <folder for the logs and the app>
#
# This runs the scripts of others, so on a Mac it runs only on one of GitHub
# (.github/workflows/real-apps.yml), after scripts/tools-of-linux.sh, and on Linux only in the image of
# real-apps/Dockerfile.
set -eu

name=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
cd "$(dirname "$0")/.."
export REAL_APPS=$PWD/real-apps

# The first line of a log with an error, or its last line.
reason() { # <log> <pattern>
    line=$(grep -aE "$2" "$1" | grep -v 'Swift Build' | head -n 1)
    echo "${line:-$(tail -n 1 "$1")}"
}

folder=.
repository=
configuration=Debug
# shellcheck source=real-apps/steps.sh
. real-apps/steps.sh
if ! is_linux; then
    on_a_mac_of_github "$name"
elif [ -z "${REAL_APPS_IMAGE:-}" ]; then
    echo "error: $name is an app of others, and is built only in the image of real-apps/Dockerfile" >&2
    exit 1
fi
# shellcheck source=real-apps/Bark.sh
. "real-apps/$name.sh"

export CI=1 COCOAPODS_DISABLE_STATS=1 COREPACK_ENABLE_DOWNLOAD_PROMPT=0 EXPO_NO_TELEMETRY=1 \
    SENTRY_DISABLE_AUTO_UPLOAD=true
as_root=
if ! is_linux; then
    # Without it, Xcode would build.
    : "${PARON_SWIFT_BUILD:?the folder with the Swift Build of Paron}"
    as_root=sudo
fi
# The scripts send files to accounts of the authors.
for host in upload.bugsnag.com firebasecrashlyticssymbols.googleapis.com; do
    echo "127.0.0.1 $host"
done | $as_root tee -a /etc/hosts >/dev/null

# There is no key for GitHub here, and some submodules have the address for one.
git config --global url.https://github.com/.insteadOf git@github.com:

# Not in /tmp: that is a link on a Mac, and the packager of React Native does not find its files there.
work=$HOME/real-app
mkdir -p "$work/source"
paron tools "$work/tools" >/dev/null
export PARON_TOOLS=$work/tools/Paron.xctoolchain/usr/bin
cd "$work/source"
if [ -n "$repository" ]; then
    git init -q
    # Submodules and large files look for this name.
    git remote add origin "$repository"
    git fetch -q --depth 1 origin "$commit"
    git checkout -q FETCH_HEAD
fi
(prepare) >"$out/prepare.log" 2>&1 || {
    echo "the steps before the build failed: $(reason "$out/prepare.log" '[Ee]rror:|^npm error|\[!\]')"
    exit 1
}

# React Native names the compiler of Hermes for a Mac. The nearest one is the one that the app uses.
hermes=$(! is_linux || find . -path '*linux64-bin/hermesc' | awk '{ print length, $0 }' | sort -n | head -n 1 | cut -d' ' -f2-)
[ -z "$hermes" ] || arguments="$arguments HERMES_CLI_PATH=$(readlink -f "$hermes")"
cd "$folder"
# shellcheck disable=SC2086 # Several arguments, none with a space.
paron xcodebuild build $arguments -configuration "$configuration" ARCHS=arm64 \
    -destination 'generic/platform=iOS Simulator' -derivedDataPath "$work/build" >"$out/build.log" 2>&1 || {
    reason "$out/build.log" '(^|: )(fatal )?error:| Error [0-9]+$|Exec format error'
    exit 1
}
cd "$work/build/Build/Products/$configuration-iphonesimulator"
tar -cf "$out/app.tar" -- *.app
