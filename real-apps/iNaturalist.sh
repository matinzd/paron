# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# Mostly Objective-C
repository=https://github.com/inaturalist/INaturalistIOS
commit=2f12912c0715823ba0bb2a440ac8dcab9f70b3fa
prepare() {
    google_file INaturalistIOS/GoogleService-Info.plist &&
        cp config.h.example INaturalistIOS/config.h &&
        change 'print "#define INatSupportTicketURL @\"https://example.com/support\"\n"
            if /^\/\/ Google oauth client id/' INaturalistIOS/config.h &&
        # A file in a format of Xcode 4, which Paron does not read.
        cp "$REAL_APPS/iNaturalist.xib" INaturalistIOS/Views/TaxonTwoNameTableViewCell.xib &&
        # The large git repository of CocoaPods has the same pods.
        change "s|^source .*CocoaPods/Specs.git.*|source 'https://cdn.cocoapods.org/'|" Podfile &&
        # The file is iNaturalist-Swift.h.
        grep -rl '"INaturalist-Swift.h"' INaturalistIOS | tr '\n' '\0' |
        xargs -0 perl -pi -e 's/"INaturalist-Swift.h"/"iNaturalist-Swift.h"/' &&
        pods . && old_networking Pods
}
arguments="-workspace iNaturalist.xcworkspace -scheme iNaturalist IPHONEOS_DEPLOYMENT_TARGET=15.0"
scenes=no
