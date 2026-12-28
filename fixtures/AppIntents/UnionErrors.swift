import AppIntents

func titles() -> [Wrong.WrongCases: DisplayRepresentation] { [:] }
let name: TypeDisplayRepresentation = "Name"

@UnionValue enum Wrong {
    case a(String), b(Int)
    static var caseDisplayRepresentations: [WrongCases: DisplayRepresentation] { titles() }
}

@UnionValue enum Unnamed {
    case a(String), b(Int)
    static var typeDisplayRepresentation: TypeDisplayRepresentation { name }
}

@UnionValue enum Right {
    case a(String), b(Int)
    static let usual = Right.a("")
    static func made() -> Right { .b(1) }
}

@available(iOS 27.2, *)
struct UsesConstant: AppIntent {
    static let title: LocalizedStringResource = "Uses a Constant"
    @Parameter(title: "Right", default: .usual) var right: Right
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.2, *)
struct UsesFunction: AppIntent {
    static let title: LocalizedStringResource = "Uses a Function"
    @Parameter(title: "Right", default: .made()) var right: Right?
    func perform() async throws -> some IntentResult { .result() }
}
