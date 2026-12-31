# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With Swift packages that have macros and a build plugin
repository=https://github.com/artem-shimanski/Neocom
commit=88aa9872b5db1aea5edde2864130007a280d1463
prepare() { sqlite_on_linux && PATH=$PATH:$PARON_TOOLS Packages/SDE/Scripts/update-sde.sh en; }
arguments="-workspace Neocom.xcworkspace -scheme Neocom -skipMacroValidation -skipPackagePluginValidation"
