// Each type has a mistake that Apple's tool finds.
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

struct CaseInDescription: AppIntent {
    static let title: LocalizedStringResource = "CaseInDescription"
    static let description: IntentDescription? = .some("Text")
    func perform() async throws -> some IntentResult { .result() }
}

struct NoneInDescription: AppIntent {
    static let title: LocalizedStringResource = "NoneInDescription"
    static let description: IntentDescription? = .none
    func perform() async throws -> some IntentResult { .result() }
}

struct FunctionInDescription: AppIntent {
    static let title: LocalizedStringResource = "FunctionInDescription"
    static let description: IntentDescription? = IntentDescription.make()
    func perform() async throws -> some IntentResult { .result() }
}

struct ShortDescription: AppIntent {
    static let title: LocalizedStringResource = "ShortDescription"
    static let description: IntentDescription? = .init("Text")
    func perform() async throws -> some IntentResult { .result() }
}

extension IntentDescription {
    static func make() -> IntentDescription { "Text" }
}

enum NoName: String, AppEnum {
    case a
    static let typeDisplayRepresentation = TypeDisplayRepresentation(stringLiteral: name())
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.a: "A"]
}

func typeName() -> TypeDisplayRepresentation { "Name" }

enum UnknownName: String, AppEnum {
    case a
    static let typeDisplayRepresentation = typeName()
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.a: "A"]
}

enum MissingCase: String, AppEnum {
    case a, b
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Missing case"
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.a: "A"]
}

struct UnknownSummary: AppIntent {
    static let title: LocalizedStringResource = "Unknown summary"
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary {
        let isLong = name().count > 1
        if isLong { return Summary("Long") } else { return Summary("Short") }
    }
    func perform() async throws -> some IntentResult { .result() }
}

enum NamedByFunction: String, AppEnum {
    case a
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Function"
    static let persistentIdentifier = name()
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.a: "A"]
}

enum NamedAtRandom: String, AppEnum {
    case a
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Random"
    static let persistentIdentifier = Bool.random() ? "a" : "b"
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.a: "A"]
}

enum Choice: String, AppEnum {
    case a, b
    static let standard = Choice.a
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Choice"
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.a: "A", .b: "B"]
}

struct UnknownValues: AppIntent {
    static let title: LocalizedStringResource = "Unknown values"
    @Parameter(title: "Choice", supportedValues: [.a, .standard]) var choice: Choice
    func perform() async throws -> some IntentResult { .result() }
}

struct UnknownNumber: AppIntent {
    static let title: LocalizedStringResource = "Unknown number"
    @Parameter(title: "Number") var number: Int
    static var parameterSummary: some ParameterSummary {
        When(\.$number, .oneOf, [1, 0x10]) { Summary("A") } otherwise: { Summary("B") }
    }
    func perform() async throws -> some IntentResult { .result() }
}
