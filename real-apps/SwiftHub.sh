# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/khoren93/SwiftHub
commit=5f44f535db8768a930d8703eb67dfec2ae37edf3
prepare() {
    only_on_a_mac SwiftHub.xcodeproj/project.pbxproj 'SCRIPT_PATH=' &&
        only_on_a_mac SwiftHub.xcodeproj/project.pbxproj '${PODS_ROOT}/SwiftLint/swiftlint' &&
        pods .
}
arguments="-workspace SwiftHub.xcworkspace -scheme SwiftHub"
