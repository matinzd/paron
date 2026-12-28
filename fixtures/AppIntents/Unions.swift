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

// MARK: - Default values

@UnionValue enum Answer { case text(String), yes(Bool), item(Item), choice(Extra?) }
@UnionValue enum Amount { case whole(Int), part(Double), genre(Genre), word(value: String?) }
@UnionValue enum Choice { case genre(Genre), part(Double), maybe(URL?), all([Int]) }

@available(iOS 27.2, *)
struct Defaults: AppIntent {
    static let title: LocalizedStringResource = "Default Values"
    @Parameter(title: "Text", default: .text("Hello")) var text: Answer
    @Parameter(title: "Yes", default: .yes(true)) var yes: Answer?
    @Parameter(title: "Genre", default: .genre(.comedy)) var genre: Choice
    @Parameter(title: "Part", default: Choice.part(1.5)) var part: Choice
    @Parameter(title: "List", default: [.text("a"), .yes(false)]) var list: [Answer]
    @Parameter(title: "Nothing", default: []) var nothing: [Answer]?
    // The description of these has no value.
    @Parameter(title: "Item", default: .item(.freeText("a"))) var item: Answer
    @Parameter(title: "Made", default: .text("\(1)")) var made: Answer
    @Parameter(title: "Made in a List", default: [.yes(true), .text("\(1)")]) var madeInList: [Answer]
    @Parameter(title: "Whole", default: .whole(1)) var whole: Amount
    @Parameter(title: "Same Kind", default: .genre(.comedy)) var sameKind: Amount
    @Parameter(title: "Optional", default: .maybe(nil)) var maybe: Choice
    @Parameter(title: "Numbers", default: .all([1])) var all: Choice
    func perform() async throws -> some IntentResult { .result() }
}
