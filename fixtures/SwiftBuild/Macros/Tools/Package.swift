// swift-tools-version: 5.9
import CompilerPluginSupport
import PackageDescription

let package = Package(
    name: "Tools",
    platforms: [.iOS(.v17), .macOS(.v13)],
    products: [.library(name: "Tools", targets: ["Tools"])],
    targets: [
        .macro(name: "ToolsMacros"),
        .target(name: "Tools", dependencies: ["ToolsMacros"]),
    ]
)
