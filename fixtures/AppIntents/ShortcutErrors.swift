import AppIntents

struct Plain: AppIntent {
    static let title: LocalizedStringResource = "Plain"
    static let persistentIdentifier = "WithText"
    @Parameter(title: "Text") var text: String
    func perform() async throws -> some IntentResult { .result() }
}

struct Hidden: AppIntent {
    static let title: LocalizedStringResource = "Hidden"
    static let isDiscoverable = false
    static let persistentIdentifier = "NotShown"
    func perform() async throws -> some IntentResult { .result() }
}

func plain() -> Plain { Plain() }

struct Wrong: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: Plain(), phrases: ["Without the app", "\(\.$text) in \(.applicationName)"])
        AppShortcut(intent: Plain(), phrases: ["\(\.$text) and \(\.$text) in \(.applicationName)"])
        AppShortcut(intent: Plain(), phrases: [AppShortcutPhrase("${other} in ${applicationName}")])
        AppShortcut(intent: Hidden(), phrases: [])
        AppShortcut(intent: plain(), phrases: [])
    }
}
