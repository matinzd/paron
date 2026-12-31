# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With many Swift packages
repository=https://github.com/horizontalsystems/unstoppable-wallet-ios
commit=192aa0180980f263ff132c68130ae28f4d6fd074
prepare() {
    cd Unstoppable/Unstoppable/Configuration && cp Config.template.xcconfig Config.xcconfig
}
arguments="-workspace Wallet.xcworkspace -scheme Development"
configuration=Debug-Dev
