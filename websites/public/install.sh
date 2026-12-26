#!/bin/sh
# Installs Paron: https://paron.dev/docs/install/
#
#     curl -fsSL https://paron.dev/install.sh | sh
#
# Paron goes to ~/.local. On Ubuntu, this also offers to install the packages and the Swift that a
# build needs. With `sh -s -- -y` in place of `sh`, it does not ask.
set -eu

version=0.1.0-alpha.4
swift=6.4
# The first Ubuntu with the packages below, and the oldest glibc that the download runs with.
ubuntu=26.04
glibc=2.35
# The linker and its tools, the libraries of C++ that Swift needs, what checks a download of Swift, and
# what Swift needs to get packages.
packages="lld-21 llvm-21 build-essential ca-certificates git gnupg openssl unzip"
guide=https://paron.dev/docs/install/

say() { printf '\n%s\n' "$*"; }
stop() { printf 'error: %s\n' "$*" >&2; exit 1; }
has() { command -v "$1" >/dev/null 2>&1; }
as_root() { if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi; }

# The script itself comes from standard input, so the answer comes from the terminal.
ask() {
    [ "$yes" = no ] || return 0
    (: </dev/tty) 2>/dev/null || return 1
    printf '%s [Y/n] ' "$1" >/dev/tty
    read -r answer </dev/tty
    case $answer in '' | [Yy]*) ;; *) return 1 ;; esac
}

# The tar of Linux unpacks the download with xz. The one of a Mac needs no other program.
install_xz() {
    if [ "$(uname -s)" = Darwin ] || has xz; then return; fi
    if ! has apt-get || ! ask "The download needs xz. Install the package xz-utils with apt?"; then
        stop "install xz first. The package is xz-utils on Ubuntu and Debian, and xz on most others"
    fi
    as_root apt-get update
    as_root apt-get install -y --no-install-recommends xz-utils
}

install_paron() {
    system=$(uname -s)-$(uname -m)
    case $system in
        Linux-x86_64 | Linux-aarch64 | Darwin-arm64) ;;
        *) stop "there is no download for $system. You can build Paron yourself: $guide#build-paron-yourself" ;;
    esac
    install_xz
    say "Installing Paron $version in ~/.local"
    # Another address is for a test of a download that is not published.
    from=${PARON_DOWNLOAD:-https://github.com/matinzd/paron/releases/download/v$version}
    curl -fL --progress-bar -o "$new/paron.tar.xz" "$from/paron-$system.tar.xz"
    tar -xJf "$new/paron.tar.xz" -C "$new"
    "$new/paron/bin/paron" --version || stop "Paron does not start here. It needs glibc $glibc or newer"
    mkdir -p ~/.local/bin ~/.local/lib
    rm -rf ~/.local/lib/paron
    mv "$new/paron/lib/paron" ~/.local/lib/
    mv "$new/paron/bin/paron" ~/.local/bin/
    add_to_path ~/.local/bin
}

# For this script, and for each new terminal.
add_to_path() {
    case ":$PATH:" in *":$1:"*) return ;; esac
    export PATH="$1:$PATH"
    case ${SHELL:-} in
        */zsh) settings=${ZDOTDIR:-$HOME}/.zshrc ;;
        */bash) settings=$HOME/.bashrc ;;
        *) say "Put $1 on the PATH of your shell."; return ;;
    esac
    line="export PATH=\"$1:\$PATH\""
    grep -qsxF "$line" "$settings" || printf '\n# Added by the installer of Paron\n%s\n' "$line" >>"$settings"
    changed=$settings
}

has_packages() (
    # shellcheck source=/dev/null
    . /etc/os-release 2>/dev/null || exit 1
    [ "$ID" = ubuntu ] && [ "${VERSION_ID%%.*}" -ge "${ubuntu%%.*}" ]
)

install_packages() {
    # shellcheck disable=SC2086 # Each word is a package.
    if dpkg -s $packages >/dev/null 2>&1; then return; fi
    say "A build needs these packages: $packages"
    if ! has_packages; then
        echo "Install them yourself. Your system can have other names for them."
        echo "For an older Ubuntu and for Debian, the ones of LLVM are at https://apt.llvm.org"
        return
    fi
    if ask "Install them with apt?"; then
        as_root apt-get update
        # shellcheck disable=SC2086
        as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends $packages
    else
        echo "Later: sudo apt install $packages"
    fi
}

install_swift() {
    case $(swiftc --version 2>/dev/null) in *"Swift version $swift"[.\ ]*) return ;; esac
    say "A build needs Swift $swift. It is a download of about 1 GB."
    if ! has gpg || ! ask "Install it with swiftly, the installer of swift.org?"; then
        echo "Later: https://www.swift.org/install/linux/"
        return
    fi
    if ! has swiftly; then
        curl -fL --progress-bar "https://download.swift.org/swiftly/linux/swiftly-$(uname -m).tar.gz" | tar -xz -C "$new"
        "$new/swiftly" init --assume-yes --skip-install --quiet-shell-followup
        # swiftly takes the home folder of the user, which is not $HOME in a container of GitHub.
        home=$(getent passwd "$(id -u)" | cut -d: -f6)
        add_to_path "${SWIFTLY_BIN_DIR:-$home/.local/share/swiftly/bin}"
    fi
    swiftly install "$swift" --use --assume-yes --post-install-file "$new/packages.sh"
    if [ -s "$new/packages.sh" ]; then
        say "Swift needs some more packages."
        as_root env DEBIAN_FRONTEND=noninteractive sh "$new/packages.sh"
    fi
}

main() {
    yes=no
    [ "${1:-}" != -y ] || yes=yes
    changed=
    new=$(mktemp -d)
    trap 'rm -rf "$new"' EXIT
    install_paron
    if [ "$(uname -s)" = Linux ]; then
        install_packages
        install_swift
    fi
    say "paron doctor"
    paron doctor || say "The lines with FAIL say what is still missing. The guide has more: $guide"
    [ -z "$changed" ] || say "Open a new terminal, or run: . $changed"
}

# At the end, so that nothing starts when only a part of this file arrives.
main "$@"
