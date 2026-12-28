// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Quotes",
    platforms: [.iOS(.v17)],
    products: [.library(name: "Quotes", targets: ["Quotes"])],
    targets: [.target(name: "Quotes")]
)
