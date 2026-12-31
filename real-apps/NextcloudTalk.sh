# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
repository=https://github.com/nextcloud/talk-ios
commit=38e62be34d7d639171cb33fea3ed9a450acd99b3
prepare() { git submodule update --init --depth 1 && pods .; }
arguments="-workspace NextcloudTalk.xcworkspace -scheme NextcloudTalk"
