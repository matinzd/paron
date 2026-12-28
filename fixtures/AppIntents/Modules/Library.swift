import AppIntents

// The code of this module is in the app, as the one of a Swift package.

public struct LibraryPackage: AppIntentsPackage {}

public enum Kind: String, AppEnum {
    case short = "s"
    case long = "l"
    case any
    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Kind"
    public static let caseDisplayRepresentations: [Kind: DisplayRepresentation] = [
        .short: "Short", .long: "Long", .any: "Any Length",
    ]
}

public struct FindFilm: AppIntent {
    public static let title: LocalizedStringResource = "Find a Film"
    @Parameter(title: "Kind", default: .short) public var kind: Kind
    public init() {}
    public func perform() async throws -> some IntentResult { .result() }
}

/// They are not App Shortcuts of the app.
public struct LibraryShortcuts: AppShortcutsProvider {
    public static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: FindFilm(), phrases: ["Find a film in \(.applicationName)"],
            shortTitle: "Find", systemImageName: "film")
    }
}
