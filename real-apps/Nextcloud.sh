# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With many storyboards
repository=https://github.com/nextcloud/ios
commit=7dd3d608bfa78ac930260d44b90f5b8d62dcdc4a
prepare() {
    google_file GoogleService-Info.plist &&
        # The script that sends files to Crashlytics.
        only_on_a_mac Nextcloud.xcodeproj/project.pbxproj '# Type a script or drag'
}
arguments="-project Nextcloud.xcodeproj -scheme Nextcloud"
