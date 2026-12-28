import AppIntents
import Framework
import Library

struct AppPackage: AppIntentsPackage {
    static var includedPackages: [any AppIntentsPackage.Type] {
        [FrameworkPackage.self, LibraryPackage.self]
    }
}

struct LendBook: AppIntent {
    static let title: LocalizedStringResource = "Lend a Book"
    @Parameter(title: "Book") var book: Book
    @Parameter(title: "Books") var books: [Book]
    @Parameter(title: "Shelf") var shelf: Shelf?
    @Parameter(title: "Other", query: Books()) var other: Book
    @Parameter(title: "Kind", default: .long) var kind: Kind
    @Parameter(title: "Other", default: .any, supportedValues: [.short, .any]) var otherKind: Kind

    static var parameterSummary: some ParameterSummary {
        Switch(\.$kind) {
            Case(.long) { Summary("Lend \(\.$book) for long") }
            Case(.any) { Summary("Lend \(\.$book) for some time") }
            DefaultCase { Summary("Lend \(\.$book)") }
        }
    }

    func perform() async throws -> some IntentResult & ReturnsValue<Book> { .result(value: book) }
}

/// The framework has one with the same name.
struct Same: AppIntent {
    static let title: LocalizedStringResource = "Same in the App"
    func perform() async throws -> some IntentResult { .result() }
}

struct OpenBook: OpenIntent {
    static let title: LocalizedStringResource = "Open a Book"
    @Parameter(title: "Book") var target: Book
    func perform() async throws -> some IntentResult { .result() }
}

struct OpenKind: OpenIntent {
    static let title: LocalizedStringResource = "Open a Kind"
    @Parameter(title: "Kind") var target: Kind
    func perform() async throws -> some IntentResult { .result() }
}

struct Room: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Room"
    static let defaultQuery = Rooms()
    let id: String
    @Property(title: "Kind") var kind: Kind
    @Property(title: "Shelves") var shelves: [Shelf]
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

struct Rooms: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Room] { [] }
}

struct OldBooks: EntityPropertyQuery {
    static let properties = QueryProperties {
        Property(\Book.$name) { EqualToComparator { $0 } }
    }
    static let sortingOptions = SortingOptions { SortableBy(\Book.$name) }
    func entities(for identifiers: [String]) async throws -> [Book] { [] }
    func entities(
        matching comparators: [String], mode: ComparatorMode, sortedBy: [Sort<Book>], limit: Int?
    ) async throws -> [Book] { [] }
}

struct ReadOldBook: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "Read an Old Book"
    static let deprecation = IntentDeprecation(message: "Use the other", replacedBy: ReadBook.self)
    func perform() async throws -> some IntentResult { .result() }
}

struct AppShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: FindFilm(), phrases: ["Find a \(\.$kind) film in \(.applicationName)"],
            shortTitle: "Find a Film", systemImageName: "film")
        AppShortcut(
            intent: ReadBook(), phrases: ["Read \(\.$book) in \(.applicationName)"],
            shortTitle: "Read a Book", systemImageName: "book")
    }
}
