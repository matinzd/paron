import AppIntents
import Library

let other: any AppIntentsPackage.Type = LibraryPackage.self

struct Package: AppIntentsPackage {
    static var includedPackages: [any AppIntentsPackage.Type] { [LibraryPackage.self, other] }
}
