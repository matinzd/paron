import AppIntents

// The code of this module is in the app, as the one of a Swift package.

public struct LibraryPackage: AppIntentsPackage {}

public enum Kind: String, AppEnum {
    case short = "s"
    case long = "l"
    case any
    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Kind"
    public static let caseDisplayRepresentations: [Kind: DisplayRepresentation] = [
        .short: "Short", .long: "Long", .any: "Any Length",
    ]
}

public struct FindFilm: AppIntent {
    public static let title: LocalizedStringResource = "Find a Film"
    @Parameter(title: "Kind", default: .short) public var kind: Kind
    public init() {}
    public func perform() async throws -> some IntentResult { .result() }
}

/// They are not App Shortcuts of the app.
public struct LibraryShortcuts: AppShortcutsProvider {
    public static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: FindFilm(), phrases: ["Find a film in \(.applicationName)"],
            shortTitle: "Find", systemImageName: "film")
    }
}

// MARK: - Types with one of Apple's schemas

@available(iOS 18.0, *)
@AppEnum(schema: .photos.albumType)
public enum AlbumType: String {
    case custom
    public static let caseDisplayRepresentations: [AlbumType: DisplayRepresentation] = [
        .custom: "Custom"
    ]
}

@available(iOS 18.0, *)
@AppEntity(schema: .photos.album)
public struct Album {
    public static let defaultQuery = Albums()
    public let id: String
    public var name: String
    public var creationDate: Date?
    public var albumType: AlbumType
    public var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(id)")
    }
}

@available(iOS 18.0, *)
public struct Albums: EntityStringQuery {
    public init() {}
    public func entities(matching string: String) async throws -> [Album] { [] }
    public func entities(for identifiers: [String]) async throws -> [Album] { [] }
}

@available(iOS 27.0, *)
@UnionValue public enum Owner {
    case person(IntentPerson)
    case name(String)
}

@available(iOS 27.0, *)
@UnionValue public enum OwnerOrKind {
    case name(String)
    case kind(Kind)
}
