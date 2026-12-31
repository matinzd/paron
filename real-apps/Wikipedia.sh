# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With Core Data
repository=https://github.com/wikimedia/wikipedia-ios
commit=d66122b86613ad694b1f0677ce4885c323b5efef
# Its own step for a computer without a team.
prepare() { scripts/setup_bundle_id ci; }
arguments="-project Wikipedia.xcodeproj -scheme Wikipedia"
