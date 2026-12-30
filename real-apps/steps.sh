# shellcheck shell=sh
# What the apps in this folder share. The file of an app calls it in `prepare`, in the folder of its
# sources.

pods() { # <folder>
    cd "$1" && pod install
}
