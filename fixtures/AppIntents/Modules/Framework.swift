import AppIntents
import Library

public struct FrameworkPackage: AppIntentsPackage {
    public static let includedPackages: [any AppIntentsPackage.Type] = [LibraryPackage.self]
}

public struct Book: AppEntity {
    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Book"
    public static let defaultQuery = Books()
    public let id: String
    @Property(title: "Name") public var name: String
    public init(id: String) { self.id = id }
    public var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

public struct Books: EntityStringQuery {
    public init() {}
    public func entities(for identifiers: [String]) async throws -> [Book] { [] }
    public func entities(matching string: String) async throws -> [Book] { [] }
}

public struct Shelf: AppEntity {
    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Shelf"
    public static let defaultQuery = Shelves()
    public let id: String
    public var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

public struct Shelves: EntityQuery {
    public init() {}
    public func entities(for identifiers: [String]) async throws -> [Shelf] { [] }
}

public struct ReadBook: AppIntent {
    public static let title: LocalizedStringResource = "Read a Book"
    @Parameter(title: "Book") public var book: Book
    @Parameter(title: "Kind") public var kind: Kind
    public init() {}
    public func perform() async throws -> some IntentResult { .result() }
}

public struct Same: AppIntent {
    public static let title: LocalizedStringResource = "Same in the Framework"
    public init() {}
    public func perform() async throws -> some IntentResult { .result() }
}
