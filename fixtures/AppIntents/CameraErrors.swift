import AppIntents
import VisualIntelligence

struct Song: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Song"
    static let defaultQuery = Songs()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Song" }
}

struct Songs: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Song] { [] }
}

struct OpenSong: OpenIntent {
    static let title: LocalizedStringResource = "Open"
    @Parameter(title: "Song") var target: Song
    func perform() async throws -> some IntentResult { .result() }
}

struct Tune: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Tune"
    static let defaultQuery = Tunes()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Tune" }
}

struct Tunes: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Tune] { [] }
}

enum Mood: String, AppEnum {
    case happy
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Mood"
    static let caseDisplayRepresentations: [Mood: DisplayRepresentation] = [.happy: "Happy"]
}

@UnionValue enum Found {
    case song(Song)
    case tune(Tune)
    case mood(Mood)
}

// Only the first one by its name counts, without a look at capital letters.
struct ZQuery: IntentValueQuery {
    func values(for input: SemanticContentDescriptor) async throws -> [String] { [] }
}

struct aQuery: IntentValueQuery {
    func values(for input: SemanticContentDescriptor) async throws -> [Found] { [] }
}

struct MQuery: IntentValueQuery {
    func values(for input: SemanticContentDescriptor) async throws -> [Song] { [] }
}

struct PQuery: IntentValueQuery {
    func values(for input: SemanticContentDescriptor?) async throws -> [Song] { [] }
}
