// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "Bonebox",
    platforms: [.macOS(.v26)],
    targets: [
        .systemLibrary(name: "CBonebox"),
        .executableTarget(name: "Bonebox", dependencies: ["CBonebox"]),
    ]
)
