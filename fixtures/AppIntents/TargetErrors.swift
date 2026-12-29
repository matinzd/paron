// Values of allowedExecutionTargets that Apple's tool refuses.
import AppIntents

let inTheApp: IntentExecutionTargets = .main

struct Condition: AppIntent {
    static let title: LocalizedStringResource = "Condition"
    static let allowedExecutionTargets: IntentExecutionTargets = Bool.random() ? .main : .default
    func perform() async throws -> some IntentResult { .result() }
}

struct Global: AppIntent {
    static let title: LocalizedStringResource = "Global"
    static let allowedExecutionTargets: IntentExecutionTargets = inTheApp
    func perform() async throws -> some IntentResult { .result() }
}

struct Raw: AppIntent {
    static let title: LocalizedStringResource = "Raw"
    static let allowedExecutionTargets: IntentExecutionTargets = IntentExecutionTargets(rawValue: 1)
    func perform() async throws -> some IntentResult { .result() }
}

struct RawInList: AppIntent {
    static let title: LocalizedStringResource = "RawInList"
    static let allowedExecutionTargets: IntentExecutionTargets = [.main, .init(rawValue: 2)]
    func perform() async throws -> some IntentResult { .result() }
}

struct ListInList: AppIntent {
    static let title: LocalizedStringResource = "ListInList"
    static let allowedExecutionTargets: IntentExecutionTargets = [[.main], .default]
    func perform() async throws -> some IntentResult { .result() }
}

struct GlobalInList: AppIntent {
    static let title: LocalizedStringResource = "GlobalInList"
    static let allowedExecutionTargets: IntentExecutionTargets = [inTheApp]
    func perform() async throws -> some IntentResult { .result() }
}

struct OfAnother: AppIntent {
    static let title: LocalizedStringResource = "OfAnother"
    static let allowedExecutionTargets: IntentExecutionTargets = Global.allowedExecutionTargets
    func perform() async throws -> some IntentResult { .result() }
}

struct Song: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Song"
    static let defaultQuery = Songs()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Song" }
}

struct Songs: EntityQuery {
    static let allowedExecutionTargets: ExecutionTargets = inTheApp
    func entities(for identifiers: [String]) async throws -> [Song] { [] }
}

struct SongsInText: IntentValueQuery {
    static let allowedExecutionTargets: ExecutionTargets = [.main, inTheApp]
    func values(for input: String) async throws -> [Song] { [] }
}

enum Helper {
    static func main() -> IntentExecutionTargets { .widgetKitExtension }
}

struct FromFunction: AppIntent {
    static let title: LocalizedStringResource = "FromFunction"
    static let allowedExecutionTargets: IntentExecutionTargets = Helper.main()
    func perform() async throws -> some IntentResult { .result() }
}

/// An entity and an enum do not need the type of the system here.
struct Album: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Album"
    static let defaultQuery = Albums()
    static let allowedExecutionTargets = (IntentExecutionTargets.main, IntentExecutionTargets.main)
    let id: String
    var displayRepresentation: DisplayRepresentation { "Album" }
}

struct Albums: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Album] { [] }
}

enum Place {
    case main
}

enum Mood: String, AppEnum {
    case happy
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Mood"
    static let caseDisplayRepresentations: [Mood: DisplayRepresentation] = [.happy: "Happy"]
    static let allowedExecutionTargets: Place = .main
}
