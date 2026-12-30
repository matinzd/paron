#!/bin/sh
# The compiler that paron gives the package manager for manifests. A manifest is a program for the
# computer that builds. With `#if os(Linux)` it can choose other targets than in Xcode, such as a
# library of Linux, which no app for iOS can use. So here the system is the one of Xcode.
set -e

# The package manager compiles the plugins of packages with it too. They look for the programs of
# this computer, so they get the real answers.
case " $* " in *" -lPackagePlugin "*) exec swiftc "$@" ;; esac

# The package manager writes the text of the manifest, with more lines, into a file of its own, and
# names that file in an overlay, which is JSON.
if [ "$1" != -vfsoverlay ]; then
    echo "error: $0: the first option is not -vfsoverlay" >&2
    exit 1
fi
manifest=$(sed -n 's/.*"external-contents":"\([^"]*\)".*/\1/p' "$2" | sed 's|\\/|/|g')
if [ ! -f "$manifest" ]; then
    echo "error: $0: $2 names no manifest" >&2
    exit 1
fi

# The lines stay where they are, for the messages of the compiler. The C library has another name
# on Linux.
sed -E '
    /^[[:space:]]*#(else)?if/ {
        s/os\([[:space:]]*(macOS|OSX)[[:space:]]*\)/true/g
        s/os\([^)]*\)/false/g
        s/canImport\([[:space:]]*Darwin[[:space:]]*\)/true/g
        s/canImport\([[:space:]]*(Glibc|Musl)[[:space:]]*\)/false/g
    }
    /^[[:space:]]*import Darwin/ s/Darwin(\.C)?/Glibc/
' "$manifest" > "$manifest.new"
mv "$manifest.new" "$manifest"
exec swiftc "$@"
