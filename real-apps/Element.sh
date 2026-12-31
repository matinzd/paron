# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With CocoaPods and Swift packages. XcodeGen makes the project
repository=https://github.com/element-hq/element-ios
commit=ca8d257de5446e1c05f177d5af8bac6551dd10ec
prepare() {
    generator=$PWD/../XcodeGen
    # For a script that checks the translations.
    is_linux || brew install -q mint || return
    git submodule update --init --depth 1 &&
        git init -q "$generator" &&
        (cd "$generator" && git fetch -q --depth 1 https://github.com/yonaskolb/XcodeGen \
            0315857eef9955f0cfa1229a2845c27024fe0ccc && git checkout -q FETCH_HEAD &&
            swift build -c release --product xcodegen -j 3) &&
        # XcodeGen asks for the name of the user, which a container does not have.
        USER=${USER:-root} LOGNAME=${LOGNAME:-root} "$generator/.build/release/xcodegen" &&
        rm -rf "$generator/.build" &&
        for start in '\"${PODS_ROOT}/SwiftLint/' '\"$PODS_ROOT/SwiftGen/' '\"${PODS_ROOT}/SwiftGen/' \
            '# homebrew uses' '\"${PODS_ROOT}/SwiftFormat/'; do
            ! grep -qF "shellScript = \"$start" Riot.xcodeproj/project.pbxproj ||
                only_on_a_mac Riot.xcodeproj/project.pbxproj "$start" || return
        done &&
        pods . && old_networking Pods
}
arguments="-workspace Riot.xcworkspace -scheme Riot"
configuration=Release
scenes=no
