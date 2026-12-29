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

@available(iOS 27.0, *)
@AppEntity(schema: .presentation.document)
public struct Presentation {
    public static let defaultQuery = PresentationQuery()
    public let id: String
    public var name: String
    public var displayRepresentation: DisplayRepresentation { "Presentation" }
}

@available(iOS 27.0, *)
public struct PresentationQuery: EntityQuery {
    public init() {}
    public func entities(for identifiers: [String]) async throws -> [Presentation] { [] }
}

@available(iOS 27.0, *)
@AppEntity(schema: .wordProcessor.document)
public struct Letter: IndexedEntity {
    public static let defaultQuery = LetterQuery()
    public let id: String
    public var name: String
    public var creationDate: Date?
    public var modificationDate: Date?
    public var displayRepresentation: DisplayRepresentation { "Letter" }
}

@available(iOS 27.0, *)
public struct LetterQuery: EntityQuery {
    public init() {}
    public func entities(for identifiers: [String]) async throws -> [Letter] { [] }
}

@available(iOS 27.0, *)
@AppEntity(schema: .browser.bookmark)
public struct Bookmark {
    public static let defaultQuery = BookmarkQuery()
    public let id: String
    public var name: String
    public var url: URL
    public var displayRepresentation: DisplayRepresentation { "Bookmark" }
}

@available(iOS 27.0, *)
public struct BookmarkQuery: EntityQuery {
    public init() {}
    public func entities(for identifiers: [String]) async throws -> [Bookmark] { [] }
}

@available(iOS 27.0, *)
@AppEntity(schema: .spreadsheet.document)
public struct Spreadsheet {
    public static let defaultQuery = SpreadsheetQuery()
    public let id: String
    public var name: String
    public var displayRepresentation: DisplayRepresentation { "Spreadsheet" }
}

@available(iOS 27.0, *)
public struct SpreadsheetQuery: EntityQuery {
    public init() {}
    public func entities(for identifiers: [String]) async throws -> [Spreadsheet] { [] }
}

@available(iOS 27.0, *)
public struct SpreadsheetOfText: IntentValueQuery {
    public init() {}
    public func values(for input: String) async throws -> [Spreadsheet] { [] }
}
