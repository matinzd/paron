// The parts of an app in which the system may run an intent or a query, since iOS 27.
import AppIntents

struct Default: AppIntent {
    static let title: LocalizedStringResource = "Default"
    static let allowedExecutionTargets: IntentExecutionTargets = .default
    func perform() async throws -> some IntentResult { .result() }
}

struct Main: AppIntent {
    static let title: LocalizedStringResource = "Main"
    static let allowedExecutionTargets: IntentExecutionTargets = .main
    func perform() async throws -> some IntentResult { .result() }
}

struct Both: AppIntent {
    static let title: LocalizedStringResource = "Both"
    static let allowedExecutionTargets: IntentExecutionTargets = [.default, .main]
    func perform() async throws -> some IntentResult { .result() }
}

struct Extensions: AppIntent {
    static let title: LocalizedStringResource = "Extensions"
    static let allowedExecutionTargets: IntentExecutionTargets = [.widgetKitExtension, .appIntentsExtension, .main]
    func perform() async throws -> some IntentResult { .result() }
}

struct Nowhere: AppIntent {
    static let title: LocalizedStringResource = "Nowhere"
    static let allowedExecutionTargets: IntentExecutionTargets = []
    func perform() async throws -> some IntentResult { .result() }
}

struct Twice: AppIntent {
    static let title: LocalizedStringResource = "Twice"
    static let allowedExecutionTargets: IntentExecutionTargets = [IntentExecutionTargets.main, .main]
    func perform() async throws -> some IntentResult { .result() }
}

struct Getter: AppIntent {
    static let title: LocalizedStringResource = "Getter"
    static var allowedExecutionTargets: IntentExecutionTargets { .appIntentsExtension }
    func perform() async throws -> some IntentResult { .result() }
}

struct Song: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Song"
    static let defaultQuery = Songs()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Song" }
}

struct Songs: EntityQuery {
    static let allowedExecutionTargets: ExecutionTargets = [.appIntentsExtension, .main]
    func entities(for identifiers: [String]) async throws -> [Song] { [] }
}

struct SongsInText: IntentValueQuery {
    static let allowedExecutionTargets: ExecutionTargets = .widgetKitExtension
    func values(for input: String) async throws -> [Song] { [] }
}

/// Its own parts count, and not the ones of its query.
struct Album: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Album"
    static let defaultQuery = Albums()
    static let allowedExecutionTargets: IntentExecutionTargets = .main
    let id: String
    var displayRepresentation: DisplayRepresentation { "Album" }
}

struct Albums: EntityQuery {
    static let allowedExecutionTargets: ExecutionTargets = .appIntentsExtension
    func entities(for identifiers: [String]) async throws -> [Album] { [] }
}

enum Mood: String, AppEnum {
    case happy
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Mood"
    static let caseDisplayRepresentations: [Mood: DisplayRepresentation] = [.happy: "Happy"]
    static let allowedExecutionTargets: IntentExecutionTargets = .main
}
