# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With CocoaPods and Swift packages, and emulators in C and C++
repository=https://github.com/rileytestut/Delta
commit=5331b81c593d3fed20acfaea4d4465c993c60f71
prepare() {
    git lfs install && git lfs pull &&
        git submodule update --init --recursive --depth 1
}
arguments="-workspace Delta.xcworkspace -scheme Delta"
