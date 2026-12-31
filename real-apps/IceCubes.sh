# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With a widget
repository=https://github.com/Dimillian/IceCubesApp
commit=98098b9c4b5928f89f338203193c2bf40ab7f38c
prepare() { cp IceCubesApp.xcconfig.template IceCubesApp.xcconfig; }
arguments="-project IceCubesApp.xcodeproj -scheme IceCubesApp"
