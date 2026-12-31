# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With Expo, which makes the project
repository=https://github.com/bluesky-social/social-app
commit=f48f479098a5b3d0c9d038343a30c838c7feedcd
prepare() {
    pnpm install --frozen-lockfile && node_modules/.bin/lingui compile &&
        npx expo prebuild --platform ios --no-install && expo_on_linux && pods ios
}
folder=ios
arguments="-workspace Bluesky.xcworkspace -scheme Bluesky"
configuration=Release
