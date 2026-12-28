// What is not in the description yet, each with a warning.
import AppIntents

struct Known: AppIntent {
    static let title: LocalizedStringResource = "Known"
    func perform() async throws -> some IntentResult { .result() }
}

struct WithSummary: AppIntent {
    static let title: LocalizedStringResource = "With summary"
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary { Summary("Use \(\.$text)") }
    func perform() async throws -> some IntentResult { .result() }
}

enum Size: String, AppEnum {
    case small
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Size"
    static let caseDisplayRepresentations: [Size: DisplayRepresentation] = [.small: "Small"]
}

struct WithEnum: AppIntent {
    static let title: LocalizedStringResource = "With an enum"
    @Parameter(title: "Size") var size: Size
    func perform() async throws -> some IntentResult { .result() }
}

struct Plays: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Plays"
    func perform() async throws -> some IntentResult { .result() }
}

struct WithFile: AppIntent {
    static let title: LocalizedStringResource = "With a file"
    func perform() async throws -> some ReturnsValue<IntentFile> {
        .result(value: IntentFile(data: Data(), filename: "a"))
    }
}

struct Generic<T: Sendable>: AppIntent {
    static var title: LocalizedStringResource { "Generic" }
    func perform() async throws -> some IntentResult { .result() }
}
