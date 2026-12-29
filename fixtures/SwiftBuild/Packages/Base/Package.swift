// swift-tools-version: 5.9
import PackageDescription

// In Xcode, a manifest always runs on a Mac.
#if os(macOS) && canImport(Darwin)
let settings: [SwiftSetting] = []
#else
let settings: [SwiftSetting] = [.define("NOT_FOR_IOS")]
#endif

let package = Package(
    name: "Base",
    products: [.library(name: "Base", targets: ["Base"])],
    targets: [.target(name: "Base", swiftSettings: settings)]
)
