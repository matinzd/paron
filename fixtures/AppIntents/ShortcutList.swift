import AppIntents

struct Read: AppIntent {
    static let title: LocalizedStringResource = "Read"
    func perform() async throws -> some IntentResult { .result() }
}

// An array in the place of the builder.
struct ListedShortcuts: AppShortcutsProvider {
    static let appShortcuts = [
        AppShortcut(intent: Read(), phrases: ["Read \(.applicationName)"], shortTitle: "Read", systemImageName: "book"),
        AppShortcut(intent: Read(), phrases: ["Look at \(.applicationName)"], shortTitle: "Look", systemImageName: "eye"),
    ]
}
