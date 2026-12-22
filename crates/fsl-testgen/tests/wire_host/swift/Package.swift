// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "WireHostFixture",
    targets: [
        .testTarget(name: "FixtureTests", path: "Tests/FixtureTests", exclude: ["wire_host.sh"])
    ]
)
