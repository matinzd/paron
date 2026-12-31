# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With Expo, which makes the project
repository=https://github.com/NMF-earth/nmf-app
commit=602cdd6a12fc3e373a1ee450a8f6fd2677f2205a
prepare() {
    yarn install --frozen-lockfile &&
        npx expo prebuild --platform ios --no-install && expo_on_linux && pods ios
}
folder=ios
arguments="-workspace NMFearth.xcworkspace -scheme NMFearth"
configuration=Release
