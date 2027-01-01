# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With Expo, which makes the project
repository=https://github.com/mrzmyr/pixy-mood-tracker-app
commit=75687c9325af626a6844e3287d962e97535674db
prepare() {
    npm install -g bun@1.3.5 && bun install --frozen-lockfile &&
        npx expo prebuild --platform ios --no-install && expo_on_linux && pods ios
}
folder=ios
arguments="-workspace Pixy.xcworkspace -scheme Pixy"
configuration=Release
# The app of the store. A script of the build reads it too.
export EXPO_PUBLIC_APP_VARIANT=production
scenes=no
