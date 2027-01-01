# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# A web app in Capacitor, so its web part is built first
repository=https://github.com/advplyr/audiobookshelf-app
commit=2b64d4749a694d93a047c172ae30f791ed013c38
prepare() {
    npm ci --no-audit --no-fund && npm run generate && npx cap copy ios &&
        with_pods npx cap update ios
}
folder=ios/App
arguments="-workspace App.xcworkspace -scheme App IPHONEOS_DEPLOYMENT_TARGET=15.0"
scenes=no
