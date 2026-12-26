// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Kit",
    products: [
        .library(name: "Kit", targets: ["Kit"]),
        .plugin(name: "Lint", targets: ["Lint"]),
    ],
    targets: [
        .target(name: "Kit"),
        .plugin(name: "Lint", capability: .buildTool()),
    ]
)
