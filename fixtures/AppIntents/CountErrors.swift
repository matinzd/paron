import AppIntents

struct Show: AppIntent {
    static let title: LocalizedStringResource = "Show"
    func perform() async throws -> some IntentResult { .result() }
}

struct Wrong: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: Show(), phrases: ["One \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Two \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Three \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Four \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Five \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Six \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Seven \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Eight \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Nine \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Ten \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
        AppShortcut(intent: Show(), phrases: ["Eleven \(.applicationName)"], shortTitle: "Show", systemImageName: "a")
    }
}
