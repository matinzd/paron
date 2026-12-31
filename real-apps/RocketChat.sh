# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/RocketChat/Rocket.Chat.ReactNative
commit=a0a671ba46288c8e15c7624399f00b60f00675eb
prepare() {
    pnpm install --frozen-lockfile --ignore-scripts &&
        # For all packages at once, the list of arguments can be too long.
        pnpm rebuild react-native-enriched-markdown @rocket.chat/mobile-crypto &&
        pnpm exec patch-package && node_of_homebrew && expo_on_linux && pods ios
}
folder=ios
arguments="-workspace RocketChat.xcworkspace -scheme RocketChat"
configuration=Release
