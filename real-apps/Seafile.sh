# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With CocoaPods, in Objective-C, with storyboards and Core Data
repository=https://github.com/haiwen/seafile-iOS
commit=e892239e6baca93ac2ac096b562f16b244fd7bca
prepare() { pods .; }
arguments="-workspace seafilePro.xcworkspace -scheme seafileApp"
