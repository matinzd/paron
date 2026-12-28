import AppIntents

struct Page: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Page"
    static let defaultQuery = Pages()
    var id: String
    var displayRepresentation: DisplayRepresentation { "One of them" }
}

struct Pages: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Page] { [] }
}

struct RecentPages: DynamicOptionsProvider {
    func results() async throws -> [Page] { [] }
}

enum Paper: String, AppEnum {
    case white, blue
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Paper"
    static let caseDisplayRepresentations: [Paper: DisplayRepresentation] = [
        .white: "White", .blue: "Blue",
    ]
}

struct OpenBook: AppIntent {
    static let title: LocalizedStringResource = "Open the Book"
    func perform() async throws -> some IntentResult { .result() }
}

struct AddPage: AppIntent {
    static let title: LocalizedStringResource = "Add a Page"
    static let persistentIdentifier = "NewPage"
    @Parameter(title: "Paper") var paper: Paper
    @Parameter(title: "After") var page: Page?
    init() {}
    init(paper: Paper) { self.paper = paper }
    func perform() async throws -> some IntentResult { .result() }
}

// Each line has one of the forms that an App Shortcut can have.
@available(iOS 18.1, macOS 15.1, *)
struct BookShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: OpenBook(), phrases: ["Open \(.applicationName)", "Read in \(.applicationName)"], shortTitle: "Open", systemImageName: "book")
        AppShortcut(intent: OpenBook(), phrases: ["Old \(.applicationName)"])
        AppShortcut(intent: AddPage(paper: .blue), phrases: ["Add a \(\.$paper) page to \(.applicationName)", "\(.applicationName) page after \(\.$page)"], shortTitle: LocalizedStringResource("add", defaultValue: "Add", table: "Titles"), systemImageName: "plus")
        AppShortcut(
            intent: AddPage(), phrases: [], shortTitle: "After", systemImageName: "plus",
            parameterPresentation: ParameterPresentation(
                for: \.$page, summary: Summary("After \(\.$page)", table: "Titles"),
                optionsCollections: {
                    OptionsCollection(RecentPages(), title: "Recent", systemImageName: "clock")
                    OptionsCollection(RecentPages(), title: LocalizedStringResource("All", table: "Titles"))
                }))
        AppShortcut(
            intent: AddPage(), phrases: [AppShortcutPhrase("Plain ${applicationName} ${paper}")], shortTitle: "Plain", systemImageName: "",
            parameterPresentation: ParameterPresentation(
                for: \.$page, summary: Summary("No parameter"),
                optionsCollections: { OptionsCollection(RecentPages(), title: "Recent") }))
        if #available(iOS 18.2, *) {
            AppShortcut(intent: OpenBook(), phrases: ["First \(.applicationName)"], shortTitle: "First", systemImageName: "1.circle")
            AppShortcut(intent: OpenBook(), phrases: ["Second \(.applicationName)"], shortTitle: "Second", systemImageName: "2.circle")
        }
        // Apple's tool takes the condition before it for this one too.
        AppShortcut(intent: OpenBook(), phrases: ["Third \(.applicationName)"], shortTitle: "Third", systemImageName: "3.circle")
        if #available(iOS 18.4, watchOS 11.4, *) {
            AppShortcut(intent: OpenBook(), phrases: ["Fourth \(.applicationName)"], shortTitle: "Fourth", systemImageName: "4.circle")
        }
    }
    static let shortcutTileColor = ShortcutTileColor.navy
    static var negativePhrases: NegativeAppShortcutPhrases {
        NegativeAppShortcutPhrases(phrases: ["Close \(.applicationName)", "Burn it"])
    }
}
