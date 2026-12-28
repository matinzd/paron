import AppIntents

// The other parts of these types are in another file.

struct Tag: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Tag"
    var id: String
    var displayRepresentation: DisplayRepresentation { "One of them" }
}

struct Place: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Place"
    static let defaultQuery = Places()
    var id: String
    var displayRepresentation: DisplayRepresentation { "One of them" }
}

struct Places: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Place] { [] }
}

enum Tone: String, AppEnum {
    case plain, loud
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Tone"
}

struct AddTag: AppIntent {
    static let title: LocalizedStringResource = "Add a Tag"
    @Parameter(title: "Tag") var tag: Tag
    @Parameter(title: "Place") var place: Place
    @Parameter(title: "Tone") var tone: Tone
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.4, *)
struct NewIntent: AppIntent {
    static let title: LocalizedStringResource = "New"
    func perform() async throws -> some IntentResult { .result() }
}

struct Late: @unchecked Sendable {
    @Parameter(title: "Tone") var tone: Tone
    func perform() async throws -> some IntentResult { .result() }
}
