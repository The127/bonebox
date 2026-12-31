// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "Bonebox",
    platforms: [.macOS(.v26)],
    products: [.executable(name: "Bonebox", targets: ["Bonebox"])],
    targets: [
        .systemLibrary(name: "CBonebox"),
        // Colours, text and components. It knows nothing about songs.
        .target(name: "BoneboxLook"),
        .target(name: "BoneboxWindow", dependencies: ["BoneboxLook", "CBonebox"]),
        .executableTarget(name: "Bonebox", dependencies: ["BoneboxWindow"]),
        // Takes pictures of the app. It isn't part of it.
        .executableTarget(name: "Pictures", dependencies: ["BoneboxLook", "BoneboxWindow"]),
    ]
)
