# shellcheck shell=sh disable=SC2016,SC2034 # Variables of the project, and of who reads this.
# With Core Data
repository=https://github.com/Automattic/simplenote-ios
commit=ed8a2f511a50052a2880b5effb31353490a9aed2
prepare() {
    cp Simplenote/SPCredentials.template.swift \
        Simplenote/SPCredentials.external-contributors.swift
}
arguments="-project Simplenote.xcodeproj -scheme Simplenote"
