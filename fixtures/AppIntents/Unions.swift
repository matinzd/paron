import AppIntents

struct Film: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Film"
    static let defaultQuery = Films()
    var id: String
    @Property(title: "Extra") var extra: Extra
    var displayRepresentation: DisplayRepresentation { "A Film" }
}

struct Films: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Film] { [] }
}

enum Genre: String, AppEnum {
    case comedy
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Genre"
    static let caseDisplayRepresentations: [Genre: DisplayRepresentation] = [.comedy: "Comedy"]
}

// Each case can have its own title.
@UnionValue enum Item {
    case film(Film), genre(Genre), films([Film])
    case freeText(String)
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "A Thing"
    static let caseDisplayRepresentations: [ItemCases: DisplayRepresentation] = [
        .film: "One Film", .films: DisplayRepresentation(title: "Films", image: .init(systemName: "film")),
        .freeText: "Text",
    ]
}

// Without titles, they are made from the names. One union can have another one in it, or itself.
@UnionValue enum Extra {
    case url2Go(URL), aBC(Bool), snake_case(Double), `class`(Date)
    case item(Item), more([Extra])
}

enum Outer {
    @available(iOS 27.1, *)
    @UnionValue enum Unused {
        case a(String), b(Int)
        static let typeDisplayRepresentation = TypeDisplayRepresentation(
            name: "Thing", numericFormat: "\(placeholder: .int) things")
    }
}

struct Look: AppIntent {
    static let title: LocalizedStringResource = "Look"
    @Parameter(title: "Item", description: "What to look at", requestValueDialog: "Which one?") var item: Item
    @Parameter(title: "Others") var others: [Item]?
    static var parameterSummary: some ParameterSummary {
        Switch(\.$item) {
            Case(.film) { Summary("Look at the film \(\.$item)") { \.$others } }
            Case([.films, .genre]) { Summary("Look at \(\.$item.value)") }
            DefaultCase { Summary("Look for \(\.$item)") }
        }
    }
    func perform() async throws -> some IntentResult & ReturnsValue<[Item]> { .result(value: [item]) }
}

struct Find: AppIntent {
    static let title: LocalizedStringResource = "Find"
    @Parameter(title: "Item") var item: Item
    static var parameterSummary: some ParameterSummary {
        When(\.$item, .equalTo, .freeText) {
            Summary("Find \(\.$item.type) \(\.$item.value)")
        } otherwise: {
            Summary("Find \(\.$item)")
        }
    }
    func perform() async throws -> some IntentResult & ReturnsValue<Item> { .result(value: item) }
}
