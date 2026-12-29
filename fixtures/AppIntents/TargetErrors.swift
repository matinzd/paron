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
