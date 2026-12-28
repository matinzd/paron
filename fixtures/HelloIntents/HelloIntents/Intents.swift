import AppIntents

struct AddNote: AppIntent {
    static let title: LocalizedStringResource = "Add a Note"
    static let description = IntentDescription("Adds a line to the notes.", categoryName: "Notes")

    @Parameter(title: "Text", default: "Hello") var text: String
    @Parameter(title: "Times", default: 2, inclusiveRange: (1, 5)) var times: Int

    func perform() async throws -> some IntentResult & ReturnsValue<Int> & ProvidesDialog {
        let old = UserDefaults.standard.string(forKey: "notes") ?? ""
        let lines = old.split(separator: "\n").map(String.init)
        let all = lines + Array(repeating: text, count: times)
        UserDefaults.standard.set(all.joined(separator: "\n"), forKey: "notes")
        return .result(value: all.count, dialog: "There are \(all.count) notes")
    }
}

struct ShowNotes: AppIntent {
    static let title: LocalizedStringResource = "Show the Notes"
    static let openAppWhenRun = true

    func perform() async throws -> some IntentResult { .result() }
}
