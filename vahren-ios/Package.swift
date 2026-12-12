// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "VahrenMobileKit",
    platforms: [
        .iOS(.v18),
        .macOS(.v15),
    ],
    products: [
        .library(
            name: "VahrenMobileKit",
            targets: ["VahrenMobileKit"]
        ),
    ],
    targets: [
        .target(
            name: "VahrenMobileKit",
            path: "Sources/VahrenMobileKit"
        ),
        .testTarget(
            name: "VahrenMobileKitTests",
            dependencies: ["VahrenMobileKit"],
            path: "Tests/VahrenMobileKitTests"
        ),
    ]
)
