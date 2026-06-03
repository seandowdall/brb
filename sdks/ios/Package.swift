// swift-tools-version: 5.10

import PackageDescription

let package = Package(
    name: "BRB",
    platforms: [
        .iOS(.v15),
        .macOS(.v12)
    ],
    products: [
        .library(name: "BRB", targets: ["BRB"])
    ],
    targets: [
        .target(name: "BRB")
    ]
)
