import AppIntents

enum Paper: String, AppEnum {
    case white
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Paper"
    static let caseDisplayRepresentations: [Paper: DisplayRepresentation] = [.white: "White"]
}

struct Papers: DynamicOptionsProvider {
    func results() async throws -> [Paper] { [] }
}

struct Add: AppIntent {
    static let title: LocalizedStringResource = "Add"
    static let papers: LocalizedStringResource = "Papers"
    @Parameter(title: "Paper") var paper: Paper
    func perform() async throws -> some IntentResult { .result() }
}

// The summary has no parameter, so the choices are not in the description. They are read all the same.
struct Shortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: Add(), phrases: ["Add to \(.applicationName)"], shortTitle: "Add", systemImageName: "plus",
            parameterPresentation: ParameterPresentation(
                for: \.$paper, summary: Summary("Papers"),
                optionsCollections: { OptionsCollection(Papers(), title: Add.papers) }))
    }
}
