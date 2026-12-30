// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Parts",
    platforms: [.iOS(.v15)],
    products: [
        .library(name: "Motor", targets: ["Motor"]),
        .library(name: "Wrap", targets: ["Wrap"]),
    ],
    targets: [
        .binaryTarget(name: "Motor", path: "Motor.xcframework"),
        .binaryTarget(name: "Cells", path: "Cells.xcframework"),
        .binaryTarget(name: "Gears", path: "Gears.xcframework"),
        .binaryTarget(name: "Spring", path: "Spring.xcframework.zip"),
        // The code of this target has the name of the framework in other letters.
        .target(name: "Turns", dependencies: ["Motor"]),
        .target(name: "Wrap", dependencies: ["Cells", "Gears", "Spring", "Turns"]),
    ]
)
