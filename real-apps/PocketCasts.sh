# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# Its keys stay empty
repository=https://github.com/Automattic/pocket-casts-ios
commit=e3d163a1ccf920b16998713aee89c67dbdc8ce58
prepare() {
    cd podcasts/Credentials && sed 's/%{[^}]*}//' ApiCredentials.tpl >LocalApiCredentials.swift
}
arguments="-project podcasts.xcodeproj -scheme pocketcasts"
