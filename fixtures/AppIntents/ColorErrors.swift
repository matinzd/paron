import AppIntents

struct Show: AppIntent {
    static let title: LocalizedStringResource = "Show"
    func perform() async throws -> some IntentResult { .result() }
}

enum Texts {
    static let color = ShortcutTileColor.red
    static let closing = NegativeAppShortcutPhrase("Close")
}

struct Wrong: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: Show(), phrases: ["Show \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
    }
    static let shortcutTileColor = Texts.color
    static let negativePhrases = NegativeAppShortcutPhrases(phrases: [Texts.closing])
}
