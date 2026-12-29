// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "OnlyPackage",
    platforms: [.iOS(.v16)],
    products: [
        .library(name: "Kit", type: .dynamic, targets: ["Kit"]),
        .executable(name: "greet", targets: ["greet"]),
    ],
    targets: [
        .target(name: "Helper"),
        .target(name: "Kit", dependencies: ["Helper"]),
        .executableTarget(name: "greet", dependencies: ["Helper"]),
        // Without a product.
        .executableTarget(name: "develop"),
    ]
)
