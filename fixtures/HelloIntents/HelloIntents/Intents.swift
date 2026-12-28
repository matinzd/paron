import AppIntents

enum Tone: String, AppEnum {
    case plain, loud
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Tone"
    static let caseDisplayRepresentations: [Tone: DisplayRepresentation] = [
        .plain: "Plain",
        .loud: DisplayRepresentation(
            title: "Loud", subtitle: "In capitals", image: .init(systemName: "speaker.wave.3")),
    ]
}

struct AddNote: AppIntent {
    static let title: LocalizedStringResource = "Add a Note"
    static let description = IntentDescription("Adds a line to the notes.", categoryName: "Notes")

    @Parameter(title: "Text", default: "Hello") var text: String
    @Parameter(title: "Times", default: 2, inclusiveRange: (1, 5)) var times: Int
    @Parameter(title: "Tone", default: .plain) var tone: Tone

    static var parameterSummary: some ParameterSummary {
        When(\.$tone, .equalTo, .loud) {
            Summary("Shout \(\.$text) in a \(\.$tone) tone") { \.$times }
        } otherwise: {
            Summary("Add \(\.$text) in a \(\.$tone) tone") { \.$times }
        }
    }

    func perform() async throws -> some IntentResult & ReturnsValue<Int> & ProvidesDialog {
        let old = UserDefaults.standard.string(forKey: "notes") ?? ""
        let lines = old.split(separator: "\n").map(String.init)
        let all = lines + Array(repeating: tone == .loud ? text.uppercased() : text, count: times)
        UserDefaults.standard.set(all.joined(separator: "\n"), forKey: "notes")
        return .result(value: all.count, dialog: "There are \(all.count) notes")
    }
}

struct ShowNotes: AppIntent {
    static let title: LocalizedStringResource = "Show the Notes"
    static let openAppWhenRun = true

    func perform() async throws -> some IntentResult { .result() }
}
