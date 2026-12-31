# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With Core Data and an app for a watch
repository=https://github.com/TortugaPower/BookPlayer
commit=d4937094b7f7fadfe6af230828e8ebd72f463abe
prepare() {
    cp BuildConfiguration/Debug.template.xcconfig BuildConfiguration/Debug.xcconfig
}
arguments="-project BookPlayer.xcodeproj -scheme BookPlayer"
