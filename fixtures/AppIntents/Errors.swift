// Each intent has a mistake that Apple's tool finds.
import AppIntents

func name() -> String { "a" }

struct NoText: AppIntent {
    static let title = LocalizedStringResource(stringLiteral: name())
    func perform() async throws -> some IntentResult { .result() }
}

struct UnknownPart: AppIntent {
    static let title: LocalizedStringResource = "A \(name())"
    func perform() async throws -> some IntentResult { .result() }
}

struct UnknownFlag: AppIntent {
    static let title: LocalizedStringResource = "Flag"
    static let openAppWhenRun = Bool.random()
    func perform() async throws -> some IntentResult { .result() }
}

struct WrongBundle: AppIntent {
    static let title = LocalizedStringResource("Bundle", bundle: .main)
    func perform() async throws -> some IntentResult { .result() }
}
