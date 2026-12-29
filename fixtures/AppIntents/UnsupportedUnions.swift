import AppIntents

@UnionValue enum Attachment { case text(String), size(IntentWidgetFamily) }

struct Attach: AppIntent {
    static let title: LocalizedStringResource = "Attach"
    @Parameter(title: "Attachment") var attachment: Attachment
    func perform() async throws -> some IntentResult { .result() }
}

struct Known: AppIntent {
    static let title: LocalizedStringResource = "Known"
    func perform() async throws -> some IntentResult { .result() }
}
