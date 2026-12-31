# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# Its web part is built first
repository=https://github.com/standardnotes/app
commit=9cd8ddcf6aca08cca504310ad3b3aa144dc93079
prepare() { yarn install --immutable && yarn build:mobile && pods packages/mobile/ios; }
folder=packages/mobile/ios
arguments="-workspace StandardNotes.xcworkspace -scheme StandardNotes IPHONEOS_DEPLOYMENT_TARGET=15.1"
configuration=Release
