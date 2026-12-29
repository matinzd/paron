// The queries that find something from a value.
import AppIntents
import CoreLocation

struct Song: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Song"
    static let defaultQuery = Songs()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Song" }
}

struct Songs: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Song] { [] }
}

enum Mood: String, AppEnum {
    case happy, sad
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Mood"
    static let caseDisplayRepresentations: [Mood: DisplayRepresentation] = [
        .happy: "Happy", .sad: "Sad",
    ]
}

@UnionValue enum Found {
    case song(Song)
    case text(String)
}

struct SongsFromText: IntentValueQuery {
    func values(for input: String) async throws -> [Song] { [] }
}

struct SongsFromPerson: IntentValueQuery {
    func values(for input: IntentPerson) async throws -> [Song] { [] }
}

struct SongsFromPlace: IntentValueQuery {
    func values(for input: CLPlacemark) async throws -> [Song] { [] }
}

struct SongsFromSong: IntentValueQuery {
    func values(for input: Song) async throws -> [Song] { [] }
}

struct SongsFromMood: IntentValueQuery {
    func values(for input: Mood) async throws -> [Song] { [] }
}

struct SongsFromTexts: IntentValueQuery {
    func values(for input: [String]) async throws -> [Song] { [] }
}

struct SongsFromOptional: IntentValueQuery {
    func values(for input: Int?) async throws -> [Song] { [] }
}

struct SongsFromUnion: IntentValueQuery {
    func values(for input: Found) async throws -> [Song] { [] }
}

struct UnionFromDate: IntentValueQuery {
    func values(for input: Date) async throws -> [Found] { [] }
}

struct TextFromNumber: IntentValueQuery {
    func values(for input: Double) async throws -> [String] { [] }
}

struct MoodFromFile: IntentValueQuery {
    func values(for input: IntentFile) async throws -> [Mood] { [] }
}

struct TextFromLink: IntentValueQuery {
    func values(for input: URL) async throws -> [String] { [] }
}

@available(iOS 27.0, *)
struct Newer: IntentValueQuery {
    func values(for input: Bool) async throws -> [Song] { [] }
}

/// It is also a query for the identifiers.
struct Both: EntityStringQuery, IntentValueQuery {
    static let findIntentDescription: IntentDescription? = "Finds songs."
    @Dependency var store: String
    func entities(for identifiers: [String]) async throws -> [Song] { [] }
    func entities(matching string: String) async throws -> [Song] { [] }
    func values(for input: String) async throws -> [Song] { [] }
}
