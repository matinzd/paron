# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/tinode/ios
commit=a4db1251549c40b7aa4f269cd79234eb4c07baff
prepare() {
    google_file GoogleService-Info.plist &&
        # The `sed -i -e` of a Mac leaves a copy that this script deletes, and the one of Linux none.
        change 's/^rm prod/rm -f prod/' Scripts/set_build_number.sh &&
        pods .
}
arguments="-workspace Tinodios.xcworkspace -scheme Tinodios IPHONEOS_DEPLOYMENT_TARGET=15.0"
scenes=no
