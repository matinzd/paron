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

struct UnknownDescription: AppIntent {
    static let title: LocalizedStringResource = "Description"
    static let description: IntentDescription? = Bool.random() ? "a" : "b"
    func perform() async throws -> some IntentResult { .result() }
}

struct UnknownPolicy: AppIntent {
    static let title: LocalizedStringResource = "Policy"
    static let authenticationPolicy: IntentAuthenticationPolicy =
        Bool.random() ? .alwaysAllowed : .requiresAuthentication
    func perform() async throws -> some IntentResult { .result() }
}

struct ListOfLists: AppIntent {
    static let title: LocalizedStringResource = "List of lists"
    func perform() async throws -> some ReturnsValue<[[String]]> { .result(value: []) }
}

struct ConstantInDescription: AppIntent {
    static let title: LocalizedStringResource = "Constant"
    static let base = "Base"
    static let description: IntentDescription? = IntentDescription(stringLiteral: base)
    func perform() async throws -> some IntentResult { .result() }
}
