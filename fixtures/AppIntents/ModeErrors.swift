// Values of supportedModes that Apple's tool refuses.
import AppIntents

struct Raw: AppIntent {
    static let title: LocalizedStringResource = "Raw"
    static let supportedModes: IntentModes = IntentModes(rawValue: 3)
    func perform() async throws -> some IntentResult { .result() }
}

struct RawInList: AppIntent {
    static let title: LocalizedStringResource = "RawInList"
    static let supportedModes: IntentModes = [IntentModes(rawValue: 3)]
    func perform() async throws -> some IntentResult { .result() }
}

struct Unknown: AppIntent {
    static let title: LocalizedStringResource = "Unknown"
    static let supportedModes: IntentModes = Bool.random() ? .background : .foreground
    func perform() async throws -> some IntentResult { .result() }
}

struct Two: AppIntent {
    static let title: LocalizedStringResource = "Two"
    static let supportedModes: IntentModes = [.foreground(.dynamic), .foreground(.deferred)]
    func perform() async throws -> some IntentResult { .result() }
}

struct UnusedFlag: AppIntent {
    static let title: LocalizedStringResource = "Unused flag"
    static let supportedModes: IntentModes = .background
    static let openAppWhenRun = Bool.random()
    func perform() async throws -> some IntentResult { .result() }
}

struct ListInList: AppIntent {
    static let title: LocalizedStringResource = "ListInList"
    static let supportedModes: IntentModes = [[.background], .foreground]
    func perform() async throws -> some IntentResult { .result() }
}

struct Union: AppIntent {
    static let title: LocalizedStringResource = "Union"
    static let supportedModes: IntentModes = IntentModes.background.union(.foreground)
    func perform() async throws -> some IntentResult { .result() }
}

struct UnionInList: AppIntent {
    static let title: LocalizedStringResource = "UnionInList"
    static let supportedModes: IntentModes = [IntentModes.background.union(.foreground)]
    func perform() async throws -> some IntentResult { .result() }
}
