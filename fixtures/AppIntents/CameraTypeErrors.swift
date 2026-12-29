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

@UnionValue enum Found {
    case song(Song)
    case text(String)
}

struct FoundInPicture: IntentValueQuery {
    func values(for input: SemanticContentDescriptor?) async throws -> [Found] { [] }
}
