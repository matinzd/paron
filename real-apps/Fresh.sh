# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# A new app of React Native, as its own command makes it
prepare() {
    npx --yes @react-native-community/cli@21.1.2 init Fresh --version 0.89.1 --skip-git-init \
        --install-pods false &&
        pods Fresh/ios
}
folder=Fresh/ios
arguments="-workspace Fresh.xcworkspace -scheme Fresh"
# The JavaScript is only in a release build.
configuration=Release
