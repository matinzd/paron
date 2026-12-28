// Enums whose cases each have one value, for a parameter that takes any of them.
import AppIntents

@UnionValue enum Item {
    /// Any text.
    case text(String)
    case number(Int), date(Date)
}

@UnionValue public enum Open { case link(URL) }

@UnionValue internal enum Plain { case text(String) }

@UnionValue fileprivate enum Hidden { case text(String) }

enum Outer {
    enum Size: String, AppEnum {
        case small
        static let typeDisplayRepresentation: TypeDisplayRepresentation = "Size"
        static let caseDisplayRepresentations: [Size: DisplayRepresentation] = [.small: "Small"]
    }

    @UnionValue enum Names {
        case `default`(Int)
        case labelled(value: String)
        case unnamed(_: Double)
        case member(Outer.Size)
        case other(Foundation.URL)
        case all([String]), several(Array<Int>)
        case maybe(Date?), perhaps(Optional<Bool>)
        case both([Int]?), nested([Foundation.URL]?)
    }
}

@available(iOS 18, *)
@available(watchOS, unavailable)
@available(macOS, unavailable, message: "Not yet")
@UnionValue enum Newer {
    case text(String)
    func other() {}
}
