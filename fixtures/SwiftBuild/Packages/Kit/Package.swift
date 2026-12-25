// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Kit",
    defaultLocalization: "en",
    platforms: [.iOS(.v16)],
    products: [
        .library(name: "Kit", targets: ["Kit"]),
        .library(name: "Shared", type: .dynamic, targets: ["Shared"]),
    ],
    dependencies: [.package(path: "../Base")],
    targets: [
        .target(
            name: "Kit",
            dependencies: ["CDouble", .product(name: "Base", package: "Base")],
            resources: [.process("Resources")],
            swiftSettings: [.define("IN_KIT")]
        ),
        .target(name: "CDouble", cSettings: [.define("FACTOR", to: "2")]),
        .target(name: "Shared"),
    ]
)
