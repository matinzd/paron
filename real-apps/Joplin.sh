# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/laurent22/joplin
commit=79a24f2a8f302112f0a5b5a8c581b283f1311033
prepare() {
    TAR_OPTIONS=--warning=no-unknown-keyword yarn install && expo_on_linux &&
        pods packages/app-mobile/ios
}
folder=packages/app-mobile/ios
arguments="-workspace Joplin.xcworkspace -scheme Joplin"
configuration=Release
