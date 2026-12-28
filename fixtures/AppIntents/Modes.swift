// The modes of iOS 26, in which an intent runs.
import AppIntents

struct Modes1: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static let supportedModes: IntentModes = .background
    func perform() async throws -> some IntentResult { .result() }
}

struct Modes2: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static let supportedModes: IntentModes = .foreground
    func perform() async throws -> some IntentResult { .result() }
}

struct Modes3: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static let supportedModes: IntentModes = [.background, .foreground]
    func perform() async throws -> some IntentResult { .result() }
}

struct Modes4: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static let supportedModes: IntentModes = [.background, .foreground(.dynamic)]
    func perform() async throws -> some IntentResult { .result() }
}

struct Modes5: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static let supportedModes: IntentModes = .foreground(.deferred)
    func perform() async throws -> some IntentResult { .result() }
}

struct Modes6: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static var supportedModes: IntentModes { [.background, .foreground(.immediate)] }
    func perform() async throws -> some IntentResult { .result() }
}

struct Modes7: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static let supportedModes = IntentModes.foreground(.dynamic)
    func perform() async throws -> some IntentResult { .result() }
}

struct Modes8: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static let openAppWhenRun = true
    static let supportedModes: IntentModes = .background
    func perform() async throws -> some IntentResult { .result() }
}

struct Modes9: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static let supportedModes: IntentModes = []
    func perform() async throws -> some IntentResult { .result() }
}

struct Modes10: AppIntent {
    static let title: LocalizedStringResource = "Modes"
    static let supportedModes: IntentModes = [.foreground, .foreground(.immediate)]
    func perform() async throws -> some IntentResult { .result() }
}
