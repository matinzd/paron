# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# A web app in Capacitor, so its web part is built first
repository=https://github.com/actualbudget/actual
commit=3158f785924fecfdb86a84575541b2c1a1e486f0
prepare() {
    yarn install --immutable &&
        yarn build:browser --mobile &&
        cd packages/mobile-client && yarn stage:www && npx cap copy ios &&
        pods ios/App
}
folder=packages/mobile-client/ios/App
arguments="-workspace App.xcworkspace -scheme App"
configuration=Release
