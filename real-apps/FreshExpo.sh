# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# A new app of Expo, as its own command makes it
prepare() {
    npx --yes create-expo-app@5.0.0 FreshExpo --template expo-template-blank-typescript@58.0.41 --yes &&
        cd FreshExpo && npx expo prebuild --platform ios --no-install && expo_on_linux && pods ios
}
folder=FreshExpo/ios
arguments="-workspace FreshExpo.xcworkspace -scheme FreshExpo"
# The JavaScript is only in a release build.
configuration=Release
