import AppIntents

struct Show: AppIntent {
    static let title: LocalizedStringResource = "Show"
    func perform() async throws -> some IntentResult { .result() }
}

enum Texts {
    static let one: AppShortcutPhrase<Show> = "One \(.applicationName)"
}

struct Wrong: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: Show(), phrases: [Texts.one], shortTitle: "Show", systemImageName: "a")
    }
}
