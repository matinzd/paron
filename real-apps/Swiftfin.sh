# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/jellyfin/Swiftfin
commit=44a1e59b25557c9d625ff147b729c8293f25ab6e
prepare() {
    # A macro of this package uses Foundation without an import, which only the Swift of a Mac takes.
    package=$PWD/../StatefulMacro
    old=08a70fe6cfb0d1c1f577ad55ad9ee3d2368d78d4
    git clone -q --branch 0.2.1 https://github.com/LePips/StatefulMacro "$package" &&
        (cd "$package" && perl -pi -e 'print "import Foundation\n" if $. == 1' \
            Sources/StatefulMacrosMacros/StatefulMacro+Input.swift &&
            git -c user.name=t -c user.email=t@t -c commit.gpgsign=false commit -qam "Import Foundation" &&
            git tag -f 0.2.1) &&
        new=$(git -C "$package" rev-parse HEAD) &&
        find . -name Package.resolved -exec perl -pi -e "s/$old/$new/" {} + &&
        git config --global "url.$package.insteadOf" https://github.com/LePips/StatefulMacro &&
        swift_format
}
# One of its scripts needs SwiftFormat, which has a program for Linux.
swift_format() {
    is_linux || return 0
    curl -fsSLo /tmp/format.zip https://github.com/nicklockwood/SwiftFormat/releases/download/0.64.8/swiftformat_linux_aarch64.zip &&
        echo "ea69b64331f3ea01a508198fee2eb62c1888ac2af1e20e07a3b85458428db996  /tmp/format.zip" | sha256sum -c &&
        unzip -oq /tmp/format.zip -d /tmp &&
        install -m755 /tmp/swiftformat_linux_aarch64 /usr/local/bin/swiftformat
}
arguments="-project Swiftfin.xcodeproj -scheme Swiftfin"
