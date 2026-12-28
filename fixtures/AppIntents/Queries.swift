// What a query can do more than find an entity by its identifier.
import AppIntents

struct Note: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
    static let defaultQuery = Notes()
    let id: String
    @Property(title: "Text") var text: String
    @Property(title: "Count") var count: Int
    @Property(title: "Date") var date: Date
    @Property(title: "Tags") var tags: [String]
    var displayRepresentation: DisplayRepresentation { "Note" }
}

struct Notes: EntityPropertyQuery, EnumerableEntityQuery, EntityStringQuery {
    static let findIntentDescription: IntentDescription? = "Finds notes."
    static let properties = QueryProperties {
        Property(\Note.$text) {
            EqualToComparator { $0 }
            NotEqualToComparator { $0 }
            ContainsComparator { $0 }
            HasPrefixComparator { $0 }
            HasSuffixComparator { $0 }
        }
        Property(\Note.$count) {
            LessThanComparator { "\($0)" }
            LessThanOrEqualToComparator { "\($0)" }
            GreaterThanComparator { "\($0)" }
            GreaterThanOrEqualToComparator { "\($0)" }
        }
        Property(\Note.$date) {
            IsBetweenComparator { "\($0) \($1)" }
        }
        Property(\Note.$tags) {
            ContainsComparator { "\($0)" }
        }
    }
    static let sortingOptions = SortingOptions {
        SortableBy(\Note.$text)
        SortableBy(\Note.$count)
    }
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
    func entities(matching string: String) async throws -> [Note] { [] }
    func allEntities() async throws -> [Note] { [] }
    func entities(
        matching comparators: [String], mode: ComparatorMode, sortedBy: [Sort<Note>], limit: Int?
    ) async throws -> [Note] { [] }
}

struct Unsorted: EntityPropertyQuery {
    static let properties = QueryProperties {
        Property(\Note.$text) { EqualToComparator { $0 } }
    }
    static let sortingOptions = SortingOptions {}
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
    func entities(
        matching comparators: [String], mode: ComparatorMode, sortedBy: [Sort<Note>], limit: Int?
    ) async throws -> [Note] { [] }
}

struct Searches: EntityStringQuery {
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
    func entities(matching string: String) async throws -> [Note] { [] }
}

struct Uses: AppIntent {
    static let title: LocalizedStringResource = "Uses"
    @Parameter(title: "Note") var note: Note
    @Parameter(title: "Unsorted", query: Unsorted()) var unsorted: Note
    @Parameter(title: "Searched", query: Searches()) var searched: [Note]
    func perform() async throws -> some IntentResult { .result() }
}

struct SharedDescription: EntityQuery {
    static let shared = IntentDescription("Shared")
    static let findIntentDescription: IntentDescription? = shared
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
}
