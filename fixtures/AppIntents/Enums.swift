// Enums as parameters and results, and how the system shows their cases.
import AppIntents

enum Size: String, AppEnum {
    case small, large = "big", other
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Size"
    static let caseDisplayRepresentations: [Size: DisplayRepresentation] = [
        .large: DisplayRepresentation(
            title: "Large", subtitle: "Very", image: .init(systemName: "star")),
        .small: "Small",
        .other: .init(title: "Other", image: .init(named: "picture"), synonyms: ["Another", "Else"]),
    ]
}

enum Count: Int, AppEnum {
    case one = 1, two
    static let persistentIdentifier = "number"
    static var typeDisplayRepresentation: TypeDisplayRepresentation {
        TypeDisplayRepresentation(
            name: "Count", numericFormat: "\(placeholder: .int) counts", synonyms: ["Number"])
    }
    static var typeDisplayName: LocalizedStringResource { "Old name" }
    static var caseDisplayRepresentations: [Count: DisplayRepresentation] {
        [.one: "One", .two: .init(stringLiteral: "Two")]
    }
}

struct Outer {
    @available(iOS 18.0, *)
    enum Inner: String, AppEnum {
        case a
        // Apple's tool takes this name for the numeric format too.
        static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "Inner")
        static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [
            .a: DisplayRepresentation(title: "A", image: .init(data: Data([1])))
        ]
    }
}

enum Texts: String, AppEnum {
    case a
    static let typeDisplayRepresentation = TypeDisplayRepresentation(
        name: LocalizedStringResource("key", defaultValue: "Texts", table: "Table"))
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [
        .a: DisplayRepresentation(
            title: LocalizedStringResource("a", table: "Table"), subtitle: "Of \(Size.small)")
    ]
}

struct Choose: AppIntent {
    static let title: LocalizedStringResource = "Choose"
    @Parameter(
        title: "Size", default: .large, requestValueDialog: "Which?",
        requestDisambiguationDialog: "Which one?", supportedValues: [.small, .large])
    var size: Size
    @Parameter(title: "Maybe") var maybe: Size?
    @Parameter(title: "Sizes") var sizes: [Size]
    @Parameter(title: "Counts", default: [.two, .one]) var counts: [Count]?
    @Parameter(title: "Input", inputConnectionBehavior: .connectToPreviousIntentResult)
    var input: Count
    func perform() async throws -> some ReturnsValue<Size> { .result(value: size) }
}

struct ChooseMany: AppIntent {
    static let title: LocalizedStringResource = "Choose many"
    func perform() async throws -> some ReturnsValue<[Count]?> { .result(value: nil) }
}

enum WithoutRawType: AppEnum {
    case first, second
    init?(rawValue: String) { self = .first }
    var rawValue: String { "raw" }
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Without a raw type"
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [
        .first: "First", .second: DisplayRepresentation(title: "Second", synonyms: []),
    ]
}

enum NamedByConstant: String, AppEnum {
    case only
    static let name = "constant"
    static let persistentIdentifier = name
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Constant"
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.only: "Only"]
}

func identifier() -> String { "function" }

struct NamedByFunction: AppIntent {
    static let title: LocalizedStringResource = "Named by a function"
    static let persistentIdentifier = identifier()
    @Parameter(title: "Value", default: .second) var value: WithoutRawType
    @Parameter(title: "Value", supportedValues: [.first]) var supported: WithoutRawType
    @Parameter(title: "Value") var constant: NamedByConstant
    func perform() async throws -> some IntentResult { .result() }
}
