# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# https://github.com/thunderbird/thunderbird-ios, with Swift packages
repository=https://github.com/thunderbird/thunderbird-ios
commit=ab98416a74a2055c0809982e6b88e5e57978c83c
# The newest swift-nio-imap needs iOS 26, and the project names no version that fits.
prepare() {
    pins=Thunderbird/Thunderbird.xcodeproj/project.xcworkspace/xcshareddata/swiftpm
    mkdir -p "$pins"
    cat >"$pins/Package.resolved" <<'PINS'
{
  "pins" : [
    {
      "identity" : "swift-nio-imap",
      "kind" : "remoteSourceControl",
      "location" : "https://github.com/apple/swift-nio-imap",
      "state" : { "branch" : "main", "revision" : "83e619c73f4be04d29b920f66570263b760e7bcb" }
    }
  ],
  "version" : 3
}
PINS
}
arguments="-project Thunderbird/Thunderbird.xcodeproj -scheme Thunderbird"
