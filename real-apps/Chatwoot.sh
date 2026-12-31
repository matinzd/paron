# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With Expo, which makes the project
repository=https://github.com/chatwoot/chatwoot-mobile-app
commit=2d49c8ad346a31923406dc3f5b4aa80cb71c0787
prepare() {
    google_file GoogleService-Info.plist &&
        sed 's/^EXPO_PUBLIC_IOS_GOOGLE_SERVICES_FILE=.*/&.\/GoogleService-Info.plist/; s|^EXPO_PUBLIC_SENTRY_DSN=$|&http://made-up@127.0.0.1/1|; s/^\(EXPO_PUBLIC_[A-Z_]*\)=$/\1=made-up/' \
            .env.example >.env &&
        pnpm install --frozen-lockfile &&
        npx expo prebuild --platform ios --no-install && expo_on_linux && pods ios
}
folder=ios
arguments="-workspace Chatwoot.xcworkspace -scheme Chatwoot"
configuration=Release
