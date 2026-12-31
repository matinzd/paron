# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/mattermost/mattermost-mobile
commit=0c1c7f3102c7a8be1d50f1de289d14efb6ae353c
prepare() {
    npm ci --no-audit --no-fund && expo_on_linux && RCT_NEW_ARCH_ENABLED=1 pods ios
}
folder=ios
arguments="-workspace Mattermost.xcworkspace -scheme Mattermost"
configuration=Release
