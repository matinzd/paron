# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/openedx/openedx-app-ios
commit=3e03f42bca3314e4bde6042dd6a47e3d891f1919
prepare() {
    # The SwiftLint for Linux in one of its packages needs the older name of this library.
    ! is_linux || ln -sf libxml2.so.16 "/usr/lib/$(uname -m)-linux-gnu/libxml2.so.2" || return
    pods .
}
arguments="-workspace OpenEdX.xcworkspace -scheme OpenEdXProd IPHONEOS_DEPLOYMENT_TARGET=17.0"
configuration=DebugProd
