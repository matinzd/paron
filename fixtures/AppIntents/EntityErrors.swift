// Mistakes in entities and queries. Apple's tool names each of them.
import AppIntents

func aTitle() -> LocalizedStringResource { "text" }
func notes() -> Notes { Notes() }

enum First {
    struct Note: AppEntity {
        static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
        static let defaultQuery = notes()
        let id: String
        var displayRepresentation: DisplayRepresentation { "Note" }
    }
}

struct Notes: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [First.Note] { [] }
}

struct Titled: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Titled"
    static let defaultQuery = AllTitled()
    let id: String
    @Property(title: aTitle()) var text: String
    var displayRepresentation: DisplayRepresentation { "Titled" }
}

struct AllTitled: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Titled] { [] }
}

struct Described: EntityQuery {
    static let findIntentDescription: IntentDescription? = Bool.random() ? "a" : "b"
    func entities(for identifiers: [String]) async throws -> [Titled] { [] }
}

struct Page: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Page"
    static let defaultQuery = Pages()
    let id: String
    @Property(title: "Text") var text: String
    var displayRepresentation: DisplayRepresentation { "Page" }
}

struct Pages: EntityPropertyQuery {
    static let properties = QueryProperties {}
    static let sortingOptions = SortingOptions {}
    func entities(for identifiers: [String]) async throws -> [Page] { [] }
    func entities(
        matching comparators: [String], mode: ComparatorMode, sortedBy: [Sort<Page>], limit: Int?
    ) async throws -> [Page] { [] }
}

struct NoComparators: EntityPropertyQuery {
    static let properties = QueryProperties { Property(\Page.$text) {} }
    static let sortingOptions = SortingOptions {}
    func entities(for identifiers: [String]) async throws -> [Page] { [] }
    func entities(
        matching comparators: [String], mode: ComparatorMode, sortedBy: [Sort<Page>], limit: Int?
    ) async throws -> [Page] { [] }
}

struct FromElsewhere: EntityPropertyQuery {
    static func options() -> EntityQuerySortingOptions<Page> { SortingOptions {} }
    static let properties = QueryProperties {
        Property(\Page.$text) { EqualToComparator { $0 } }
    }
    static let sortingOptions = options()
    func entities(for identifiers: [String]) async throws -> [Page] { [] }
    func entities(
        matching comparators: [String], mode: ComparatorMode, sortedBy: [Sort<Page>], limit: Int?
    ) async throws -> [Page] { [] }
}

struct WithQuery: AppIntent {
    static let title: LocalizedStringResource = "With a query"
    @Parameter(title: "Note", query: notes()) var note: First.Note
    func perform() async throws -> some IntentResult { .result() }
}

struct NamedByFunction: EntityQuery {
    static let persistentIdentifier = identifier()
    func entities(for identifiers: [String]) async throws -> [Titled] { [] }
}

func identifier() -> String { "function" }

struct Paper: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Paper"
    static let defaultQuery = Papers()
    let id: String
    @Property(title: "Size") var size: Int
    var displayRepresentation: DisplayRepresentation { "Paper" }
}

struct Papers: EntityPropertyQuery {
    static let properties = QueryProperties {
        Property(\Page.$text, entityProvider: { _ in Page(id: "") }) { EqualToComparator { $0 } }
    }
    static let sortingOptions = SortingOptions {}
    func entities(for identifiers: [String]) async throws -> [Paper] { [] }
    func entities(
        matching comparators: [String], mode: ComparatorMode, sortedBy: [Sort<Paper>], limit: Int?
    ) async throws -> [Paper] { [] }
}

@available(iOS 26.0, *)
struct Pen: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Pen"
    static let defaultQuery = Pens()
    let id: String
    @ComputedProperty(title: aTitle()) var color: String { "" }
    var displayRepresentation: DisplayRepresentation { "Pen" }
}

@available(iOS 26.0, *)
struct Pens: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Pen] { [] }
}
