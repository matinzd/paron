# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With CocoaPods and Swift packages, a widget and an app for a watch
repository=https://github.com/vinhnx/Clendar
commit=56128a0eebb8d41078590060283591f5bc1e84c1
prepare() {
    # The file that rswift makes is in the repository.
    only_on_a_mac Clendar.xcodeproj/project.pbxproj '\"$PODS_ROOT/R.swift/rswift\"' && pods .
}
arguments="-workspace Clendar.xcworkspace -scheme Clendar"
