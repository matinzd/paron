# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/BlueWallet/BlueWallet
commit=1a6252c303db3a9b44912475dc41c33f73b98568
prepare() {
    npm ci --no-audit --no-fund &&
        # It sends files to an account of the authors.
        echo "exit 0" >node_modules/@bugsnag/react-native/bugsnag-react-native-xcode.sh &&
        plist_buddy_on_linux && expo_on_linux && pods ios
}
folder=ios
arguments="-workspace BlueWallet.xcworkspace -scheme BlueWallet"
configuration=Release
