# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/videolan/vlc-ios
commit=b4dd91940485d789c6c036c8f70067653d5b2bdd
prepare() {
    # The project names this folder with a small letter.
    [ -e Buildsystem/tools ] || ln -s Tools Buildsystem/tools || return
    pods .
}
arguments="-workspace VLC.xcworkspace -scheme VLC-iOS-no-watch"
