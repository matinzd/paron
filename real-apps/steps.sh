# shellcheck shell=sh
# What the apps in this folder share. The file of an app calls it in `prepare`, in the folder of its
# sources. On a Mac, the steps for Linux do nothing.

# Change lines of files with an expression of Perl. A file that is not there is an error.
change() { # <expression> <file>...
    perl -Mwarnings=FATAL,inplace -pi -e "$@"
}

is_linux() { [ "$(uname)" = Linux ]; }

# Scripts of others and their apps run only on a Mac that is thrown away afterwards, or in Linux on it.
on_a_mac_of_github() { # <name>
    [ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || {
        echo "error: $1 is an app of others, and is built and opened only on the Macs of GitHub" >&2
        exit 1
    }
}

# Run a command that is or that starts `pod install`. docs/SWIFT_BUILD.md says why it needs these
# variables on Linux.
with_pods() { # <command>...
    if is_linux; then
        (unset SWIFT_VERSION && PATH=$PATH:$PARON_TOOLS build_alias=aarch64-unknown-linux-gnu \
            TAR_OPTIONS='--exclude=._*' "$@")
    else
        "$@"
    fi
}

pods() { # <folder>
    cd "$1" && with_pods pod install
}

# The steps for Expo of docs/SWIFT_BUILD.md, for each place where a package manager put a module.
expo_on_linux() {
    is_linux || return 0
    find . -type d -path '*node_modules/expo-modules-jsi' -prune -exec readlink -f {} + | sort -u |
        while read -r module; do
            all=$(dirname "$module")
            sed -i -E "s#(xcrun --sdk macosx )?clang -x c#clang -target arm64-apple-ios16.4 -nostdlib --ld-path=$PARON_TOOLS/ld -x c#" \
                "$module/apple/scripts/create-stub-xcframework.sh" &&
                for macros in "$all"/@expo/modules-macros-linux-*/ExpoModulesMacros; do
                    [ ! -f "$macros" ] || cp "$macros" "$all/expo-modules-macros/apple/ExpoModulesMacros"
                done || exit
        done &&
        # Expo 57 has the sources of its macros, and the program only for a Mac.
        find . -path '*@expo/expo-modules-macros-plugin/apple/Package.swift' -exec readlink -f {} + | sort -u |
        while read -r package; do
            folder=$(dirname "$package")
            swift build --package-path "$folder" -c release </dev/null &&
                cp "$folder/.build/release/ExpoModulesMacros" "$folder/ExpoModulesMacros-tool" || exit
        done &&
        find . "$HOME" -path '*expo-modules-autolinking/build/platforms/apple/apple.js' \
            -exec sed -i "s/process.platform !== 'darwin'/false/" {} +
}

# A script of the project that starts with this text does nothing on Linux, because it calls a program
# that is only for a Mac. A text that is not there is an error.
only_on_a_mac() { # <project.pbxproj> <start of the script, as the file has it>
    is_linux || return 0
    grep -qF "shellScript = \"$2" "$1" || {
        echo "error: no script in $1 starts with $2" >&2
        return 1
    }
    START=$2 perl -Mwarnings=FATAL,inplace -pi -e \
        's/shellScript = "\K(?=\Q$ENV{START}\E)/[ \\"\$(uname)\\" = Darwin ] || exit 0\\n/' "$1"
}

# The clang of Swift takes no literal of Objective-C in a constexpr, which react-native-screens 4.11
# to 4.23 has (docs/LIMITATIONS.md).
screens_on_linux() { # <folder with node_modules>...
    is_linux || return 0
    for folder in "$@"; do
        change 's/^static constexpr auto DEFAULT_TITLE/static const auto DEFAULT_TITLE/' \
            "$folder/node_modules/react-native-screens/ios/RNSScreenStackHeaderConfig.mm" || return
    done
}

# The settings of a Firebase account that does not exist.
google_file() { # <where the project wants it>
    cp "$REAL_APPS/GoogleService-Info.plist" "$1"
}

# Some scripts have the paths of a Mac in them.
plist_buddy_on_linux() {
    is_linux || return 0
    mkdir -p /usr/libexec && ln -sf "$PARON_TOOLS/PlistBuddy" /usr/libexec/PlistBuddy
}
node_of_homebrew() {
    is_linux || return 0
    mkdir -p /opt/homebrew/bin && ln -sf "$(command -v node)" /opt/homebrew/bin/node
}

# AFNetworking of old versions has an import that the newest clang refuses.
old_networking() { # <folder of the pods>
    chmod u+w "$1"/AFNetworking/AFNetworking/*.m &&
        perl -ni -e 'print unless m|import <netinet6/in6.h>|' "$1"/AFNetworking/AFNetworking/*.m
}

# A program of a package that runs on this computer can use SQLite with the name of Apple's module.
sqlite_on_linux() {
    is_linux || return 0
    mkdir -p /usr/include/SQLite3 &&
        echo 'module SQLite3 [system] { header "/usr/include/sqlite3.h" link "sqlite3" export * }' \
            >/usr/include/SQLite3/module.modulemap
}
