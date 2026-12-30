# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# https://github.com/Finb/Bark, with CocoaPods and extensions
repository=https://github.com/Finb/Bark
commit=e050be4b4a8efdabaefdc74c48152f262be585ca
prepare() { pods .; }
arguments="-workspace Bark.xcworkspace -scheme Bark"
