# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# React Native
repository=https://github.com/jitsi/jitsi-meet
commit=4e71bbc5ab578931ce6eac9ef471a9069b8b05af
prepare() { npm install --no-audit --no-fund && screens_on_linux . && pods ios && hermes; }
# A script of the pod replaces Hermes at the start of a build for Release, while the project of the
# app reads it. So do it before.
hermes() {
    cd Pods || return
    version=$(basename hermes-engine-artifacts/hermes-ios-*-release.tar.gz -release.tar.gz)
    node ../../node_modules/react-native/sdks/hermes-engine/utils/replace_hermes_version.js \
        -c Release -r "${version#hermes-ios-}" -p "$PWD"
}
folder=ios
arguments="-workspace jitsi-meet.xcworkspace -scheme JitsiMeet IPHONEOS_DEPLOYMENT_TARGET=15.1"
configuration=Release
scenes=no
