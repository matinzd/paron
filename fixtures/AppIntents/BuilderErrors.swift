import AppIntents

struct Empty: AppShortcutsProvider {
    static let shortcutTileColor = [ShortcutTileColor.red][0]
    static var negativePhrases: NegativeAppShortcutPhrases { make() }
    static func make() -> NegativeAppShortcutPhrases { .init(phrases: []) }
    static var appShortcuts: [AppShortcut] {}
}
