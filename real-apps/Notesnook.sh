# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# Its editor is built first
repository=https://github.com/streetwriters/notesnook
commit=1d4d9accaefbce11c795f6fe842a1fb584313e1c
prepare() {
    npm ci --no-audit --no-fund && npm run tx -- editor-mobile:build &&
        screens_on_linux apps/mobile && pods apps/mobile/ios
}
folder=apps/mobile/ios
arguments="-workspace Notesnook.xcworkspace -scheme Notesnook IPHONEOS_DEPLOYMENT_TARGET=15.6"
configuration=Release
scenes=no
