// The sentence with the parameters, and the conditions for it.
import AppIntents

enum Size: String, AppEnum {
    case small, large = "big", other
    static let persistentIdentifier = "size"
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Size"
    static let caseDisplayRepresentations: [Size: DisplayRepresentation] = [
        .small: "Small", .large: "Large", .other: "Other",
    ]
    static let standard = Size.large
}

let word = "word"

struct Summary1: AppIntent {
    static let title: LocalizedStringResource = "Summary 1"
    @Parameter(title: "Text") var text: String
    @Parameter(title: "Size") var size: Size
    static var parameterSummary: some ParameterSummary {
        Summary("Use \(\.$text) and \(\.$size)")
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary2: AppIntent {
    static let title: LocalizedStringResource = "Summary 2"
    @Parameter(title: "Text") var text: String
    @Parameter(title: "Flag") var flag: Bool
    @Parameter(title: "Size") var size: Size
    static var parameterSummary: some ParameterSummary {
        Summary("Use \(\.$text)", table: "Table") { \.$flag; \.$size }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary3: AppIntent {
    static let title: LocalizedStringResource = "Summary 3"
    static var parameterSummary: some ParameterSummary {
        Summary("Nothing")
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary4: AppIntent {
    static let title: LocalizedStringResource = "Summary 4"
    static var parameterSummary: some ParameterSummary {
        Summary()
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary5: AppIntent {
    static let title: LocalizedStringResource = "Summary 5"
    @Parameter(title: "Text") var text: String
    @Parameter(title: "Flag") var flag: Bool
    static var parameterSummary: some ParameterSummary {
        Summary { \.$text; \.$flag }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary6: AppIntent {
    static let title: LocalizedStringResource = "Summary 6"
    @Parameter(title: "Text") var text: String
    @Parameter(title: "Flag") var flag: Bool
    static var parameterSummary: some ParameterSummary {
        When(\.$flag, .equalTo, true) { Summary("Yes \(\.$text)") } otherwise: { Summary("No") { \.$text } }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary7: AppIntent {
    static let title: LocalizedStringResource = "Summary 7"
    @Parameter(title: "Whole") var whole: Int?
    static var parameterSummary: some ParameterSummary {
        When(\.$whole, .hasAnyValue) { Summary("Any") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary8: AppIntent {
    static let title: LocalizedStringResource = "Summary 8"
    @Parameter(title: "Whole") var whole: Int?
    static var parameterSummary: some ParameterSummary {
        When(\.$whole, .hasNoValue) { Summary("None") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary9: AppIntent {
    static let title: LocalizedStringResource = "Summary 9"
    @Parameter(title: "Whole") var whole: Int?
    static var parameterSummary: some ParameterSummary {
        When(\.$whole, .equalTo, 5) { Summary("Five") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary10: AppIntent {
    static let title: LocalizedStringResource = "Summary 10"
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary {
        When(\.$text, .notEqualTo, "x") { Summary("Not x") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary11: AppIntent {
    static let title: LocalizedStringResource = "Summary 11"
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary {
        When(\.$text, .oneOf, ["x", "y"]) { Summary("One") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary12: AppIntent {
    static let title: LocalizedStringResource = "Summary 12"
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary {
        When(\.$text, .equalTo, word) { Summary("Not known here") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary13: AppIntent {
    static let title: LocalizedStringResource = "Summary 13"
    @Parameter(title: "Number") var number: Double
    static var parameterSummary: some ParameterSummary {
        When(\.$number, .lessThan, 2.5) { Summary("Less") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary14: AppIntent {
    static let title: LocalizedStringResource = "Summary 14"
    @Parameter(title: "Number") var number: Double
    static var parameterSummary: some ParameterSummary {
        When(\.$number, .lessThanOrEqualTo, 3) { Summary("Less") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary15: AppIntent {
    static let title: LocalizedStringResource = "Summary 15"
    @Parameter(title: "Number") var number: Double
    static var parameterSummary: some ParameterSummary {
        When(\.$number, .greaterThan, 3) { Summary("More") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary16: AppIntent {
    static let title: LocalizedStringResource = "Summary 16"
    @Parameter(title: "Number") var number: Double
    static var parameterSummary: some ParameterSummary {
        When(\.$number, .greaterThanOrEqualTo, 3) { Summary("More") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary17: AppIntent {
    static let title: LocalizedStringResource = "Summary 17"
    @Parameter(title: "Date") var date: Date
    static var parameterSummary: some ParameterSummary {
        When(\.$date, .greaterThan, Date(timeIntervalSince1970: 5)) { Summary("Later") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary18: AppIntent {
    static let title: LocalizedStringResource = "Summary 18"
    @Parameter(title: "Size") var size: Size
    static var parameterSummary: some ParameterSummary {
        When(\.$size, .equalTo, .large) { Summary("Large") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary19: AppIntent {
    static let title: LocalizedStringResource = "Summary 19"
    @Parameter(title: "Size") var size: Size
    static var parameterSummary: some ParameterSummary {
        When(\.$size, .oneOf, [.small, .large]) { Summary("One") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary20: AppIntent {
    static let title: LocalizedStringResource = "Summary 20"
    @Parameter(title: "Size") var size: Size
    static var parameterSummary: some ParameterSummary {
        Switch(\.$size) { Case(.small) { Summary("Small") }; Case([.large, .other]) { Summary("Big") }; DefaultCase { Summary("Rest") } }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary21: AppIntent {
    static let title: LocalizedStringResource = "Summary 21"
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary {
        Switch(\.$text) { Case("x") { Summary("x") }; Case(word) { Summary("Word") }; DefaultCase { Summary("Rest") } }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary22: AppIntent {
    static let title: LocalizedStringResource = "Summary 22"
    @Parameter(title: "Flag") var flag: Bool
    @Parameter(title: "Whole") var whole: Int?
    static var parameterSummary: some ParameterSummary {
        Switch(\.$whole) { Case([1, 2]) { When(\.$flag, .equalTo, false) { Summary("A") } otherwise: { Summary("B") } }; DefaultCase { Summary("Rest") } }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary23: AppIntent {
    static let title: LocalizedStringResource = "Summary 23"
    @Parameter(title: "Size") var size: Size
    static var parameterSummary: some ParameterSummary {
        When(\.$size, .equalTo, .standard) { Summary("Not a case") } otherwise: { Summary() }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Summary24: AppIntent {
    static let title: LocalizedStringResource = "Summary 24"
    @Parameter(title: "Size") var size: Size
    static var parameterSummary: some ParameterSummary {
        Switch(\.$size) { Case(.standard) { Summary("Not a case") }; Case([.small, .standard]) { Summary("Both") }; DefaultCase { Summary("Rest") } }
    }
    func perform() async throws -> some IntentResult { .result() }
}

func tableName() -> String { "Table" }

struct Hexadecimal: AppIntent {
    static let title: LocalizedStringResource = "Hexadecimal"
    @Parameter(title: "Decimal") var decimal: Double
    static var parameterSummary: some ParameterSummary {
        When(\.$decimal, .oneOf, [1, 0x1p3]) {
            Summary("One", table: tableName())
        } otherwise: {
            Switch(\.$decimal) {
                Case(0x10) { Summary("Two") }
                DefaultCase { Summary("Three") }
            }
        }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct TextsWithLiterals: AppIntent {
    static let title: LocalizedStringResource = "Texts with literals"
    static let constant = "constant"
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary {
        When(\.$text, .oneOf, ["b", "a\(1)"]) {
            Summary("One")
        } otherwise: {
            When(\.$text, .oneOf, ["b", "a\(constant)"]) {
                Summary("Two")
            } otherwise: {
                When(\.$text, .equalTo, "a\(1)") {
                    Summary("Three")
                } otherwise: {
                    Switch(\.$text) {
                        Case(["b", "a\(1)"]) { Summary("Four") }
                        DefaultCase { Summary("Five") }
                    }
                }
            }
        }
    }
    func perform() async throws -> some IntentResult { .result() }
}
