// What is not in the description yet, each with a warning.
import AppIntents
import WidgetKit

struct Known: AppIntent {
    static let title: LocalizedStringResource = "Known"
    func perform() async throws -> some IntentResult { .result() }
}

struct Note: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
    static let defaultQuery = Notes()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Note" }
}

struct Notes: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
}

struct WithEntity: AppIntent {
    static let title: LocalizedStringResource = "With an entity"
    @Parameter(title: "Note") var note: Note
    func perform() async throws -> some IntentResult { .result() }
}

struct WithSummary: AppIntent {
    static let title: LocalizedStringResource = "With a summary"
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary {
        When(widgetFamily: .equalTo, .systemSmall) {
            Summary("Small \(\.$text)")
        } otherwise: {
            Summary("Large \(\.$text)")
        }
    }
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
