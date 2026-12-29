import AppIntents
import SwiftUI

struct Note: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
    static let defaultQuery = NoteQuery()
    var id: String
    var displayRepresentation: DisplayRepresentation { "Text" }
}

struct NoteQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
}

struct Folder: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Folder"
    static let defaultQuery = FolderQuery()
    var id: String
    var displayRepresentation: DisplayRepresentation { "Text" }
}

struct FolderQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Folder] { [] }
}

enum Speed: String, AppEnum {
    case slow, fast
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Speed"
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.slow: "Slow", .fast: "Fast"]
}

struct Clock: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "Clock"
    @Parameter(title: "Zone", default: "UTC") var zone: String
    @Parameter(title: "Note") var note: Note?
    @Parameter(title: "Notes", size: 3) var notes: [Note]?
    @Parameter(title: "More", size: [.systemSmall: 2, .systemLarge: IntentCollectionSize(min: 1, max: 6)]) var more: [Note]?
    @Parameter(title: "One", size: IntentCollectionSize(exactly: 1)) var one: [Note]?
    @Parameter(title: "None", size: [:]) var none: [Note]?
    static var parameterSummary: some ParameterSummary {
        When(widgetFamily: .equalTo, .systemSmall) {
            Summary("Small \(\.$zone)")
        } otherwise: {
            When(widgetFamily: .oneOf, [.systemMedium, .accessoryCorner, .systemLarge]) {
                Summary("Large \(\.$zone)")
            } otherwise: {
                When(widgetFamily: .oneOf, [.accessoryInline]) {
                    Summary("Inline")
                } otherwise: {
                    Summary("Other")
                }
            }
        }
    }
}

let unknown = IntentWidgetFamily.systemLarge

struct Families: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "Families"
    static var parameterSummary: some ParameterSummary {
        Switch(.widgetFamily) {
            Case(.systemSmall) { Summary("Small") }
            Case([.accessoryCorner, .accessoryCircular]) { Summary("Circular") }
            Case(.accessoryCorner) { Summary("Corner") }
            Case([.systemMedium, .systemLarge]) { Summary("Large") }
            Case([.accessoryInline]) { Summary("Inline") }
            Case(unknown) { Summary("Unknown") }
            Case([.systemMedium, unknown]) { Summary("Unknown in a list") }
            DefaultCase { Summary("Other") }
        }
    }
}

struct OpenWidget: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "OpenWidget"
    static let openAppWhenRun = true
    static let isDiscoverable = false
}

struct WidgetThatRuns: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "WidgetThatRuns"
    func perform() async throws -> some IntentResult { .result() }
}

struct NeverEnds: AppIntent {
    static let title: LocalizedStringResource = "NeverEnds"
    func perform() async throws -> Swift.Never { fatalError() }
}

@available(iOS 18, *)
struct Light: ControlConfigurationIntent {
    static let title: LocalizedStringResource = "Light"
    @Parameter(title: "Note") var note: Note?
}

struct Turn: SetValueIntent, LiveActivityIntent {
    static let title: LocalizedStringResource = "Turn"
    @Parameter(title: "Value") var value: Bool
    @Parameter(title: "Note") var note: Note
    func perform() async throws -> some IntentResult { .result() }
}

struct Play: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Play"
    func perform() async throws -> some IntentResult { .result() }
}

struct OldPlay: AudioStartingIntent {
    static let title: LocalizedStringResource = "OldPlay"
    func perform() async throws -> some IntentResult { .result() }
}

struct OldActivity: LiveActivityStartingIntent, LiveActivityIntent {
    static let title: LocalizedStringResource = "OldActivity"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18, *)
struct Record: AudioRecordingIntent {
    static let title: LocalizedStringResource = "Record"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18, *)
struct Photo: CameraCaptureIntent {
    static let title: LocalizedStringResource = "Photo"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18, *)
struct Talk: PushToTalkTransmissionIntent {
    static let title: LocalizedStringResource = "Talk"
    func perform() async throws -> some IntentResult { .result() }
}

struct OpenNote: OpenIntent {
    static let title: LocalizedStringResource = "OpenNote"
    @Parameter(title: "Target") var target: Note
    @Parameter(title: "Zoom") var zoom: Int?
}

struct OpenFolder: OpenIntent {
    static let title: LocalizedStringResource = "OpenFolder"
    static let openAppWhenRun = false
    @Parameter(title: "Target") var target: Folder
    func perform() async throws -> some IntentResult { .result() }
}

struct OpenSpeed: OpenIntent {
    static let title: LocalizedStringResource = "OpenSpeed"
    @Parameter(title: "Target") var target: Speed
    func perform() async throws -> some IntentResult { .result() }
}

struct DeleteNotes: DeleteIntent {
    static let title: LocalizedStringResource = "DeleteNotes"
    @Parameter(title: "Entities") var entities: [Note]
    @Parameter(title: "Reason") var reason: String
    func perform() async throws -> some IntentResult { .result() }
}

struct Copy: ProgressReportingIntent {
    static let title: LocalizedStringResource = "Copy"
    func perform() async throws -> some IntentResult { .result() }
}

struct Continue: ForegroundContinuableIntent {
    static let title: LocalizedStringResource = "Continue"
    func perform() async throws -> some IntentResult { .result() }
}

struct ContinueLater: ForegroundContinuableIntent {
    static let title: LocalizedStringResource = "ContinueLater"
    static let openAppWhenRun = true
    func perform() async throws -> some IntentResult { .result() }
}

struct Pause: PauseWorkoutIntent, ResumeWorkoutIntent {
    static let title: LocalizedStringResource = "Pause"
    func perform() async throws -> some IntentResult { .result() }
}

struct Run: StartWorkoutIntent {
    static let title: LocalizedStringResource = "Run"
    static var suggestedWorkouts: [Run] { [] }
    @Parameter(title: "Speed") var workoutStyle: Speed
    var displayRepresentation: DisplayRepresentation { "Run" }
    init() {}
    func perform() async throws -> some IntentResult { .result() }
}

struct Focus: SetFocusFilterIntent {
    static let title: LocalizedStringResource = "Focus"
    @Parameter(title: "Name") var name: String?
    var displayRepresentation: DisplayRepresentation { "Focus" }
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.2, *)
struct Find: ShowInAppSearchResultsIntent {
    static let title: LocalizedStringResource = "Find"
    static let searchScopes: [StringSearchScope] = [.movies, .tv]
    @Parameter(title: "Criteria") var criteria: StringSearchCriteria
    @Parameter(title: "Place") var place: String?
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.2, *)
struct FindAll: ShowInAppSearchResultsIntent {
    static let title: LocalizedStringResource = "FindAll"
    static let searchScopes: [StringSearchScope] = StringSearchScope.allCases
    @Parameter(title: "Criteria") var criteria: StringSearchCriteria
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.2, *)
struct FindAny: ShowInAppSearchResultsIntent {
    static let title: LocalizedStringResource = "FindAny"
    static let searchScopes: [StringSearchScope] = []
    @Parameter(title: "Criteria") var criteria: StringSearchCriteria
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.2, *)
struct FindSomewhere: ShowInAppSearchResultsIntent {
    static let title: LocalizedStringResource = "FindSomewhere"
    @Parameter(title: "Criteria") var criteria: StringSearchCriteria
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.2, *)
let category = VideoCategory.tv

@available(iOS 17.2, *)
struct Watch: PlayVideoIntent {
    static let title: LocalizedStringResource = "Watch"
    static let supportedCategories: [VideoCategory] = [.movies, category, .freeform]
    @Parameter(title: "Term") var term: String
    @Parameter(title: "Place") var place: String
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 17.2, *)
struct WatchAll: PlayVideoIntent {
    static let title: LocalizedStringResource = "WatchAll"
    static let supportedCategories: [VideoCategory] = VideoCategory.allCases
    @Parameter(title: "Term") var term: String
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18, *)
struct Link: URLRepresentableIntent {
    static let title: LocalizedStringResource = "Link"
    static var urlRepresentation: URLRepresentation { "https://example.com/\(\.$name)" }
    @Parameter(title: "Name") var name: String
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18, *)
struct LinkOnly: URLRepresentableIntent {
    static let title: LocalizedStringResource = "Link Only"
    static var urlRepresentation: URLRepresentation { "https://example.com/\(\.$name)" }
    @Parameter(title: "Name") var name: String
}

@available(iOS 18, *)
struct OpenLink: OpenIntent, URLRepresentableIntent {
    static let title: LocalizedStringResource = "Open Link"
    static let isDiscoverable = true
    static var urlRepresentation: URLRepresentation { "https://example.com/a" }
    @Parameter(title: "Size") var target: Door
}

enum Door: String, AppEnum {
    case front
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Door"
    static let caseDisplayRepresentations: [Door: DisplayRepresentation] = [.front: "Front"]
}

struct NoMigration: AppIntent {
    static let title: LocalizedStringResource = "No Migration"
    static let intentClassName = "SomeOldIntent"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 26.4, *)
struct Undo: UndoableIntent, CancellableIntent {
    static let title: LocalizedStringResource = "Undo"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27, *)
struct Long: LongRunningIntent {
    static let title: LocalizedStringResource = "Long"
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 26, *)
struct Card: SnippetIntent {
    static let title: LocalizedStringResource = "Card"
    func perform() async throws -> some IntentResult & ShowsSnippetView { .result(view: Text("Card")) }
}

@available(iOS 26, *)
struct FoundCard: SnippetIntent {
    static let title: LocalizedStringResource = "FoundCard"
    static let isDiscoverable = true
    func perform() async throws -> some IntentResult & ShowsSnippetView { .result(view: Text("Card")) }
}

@available(iOS 26, *)
struct ShowCard: AppIntent {
    static let title: LocalizedStringResource = "ShowCard"
    func perform() async throws -> some IntentResult & ShowsSnippetIntent & ProvidesDialog {
        .result(dialog: "Card", snippetIntent: Card())
    }
}

@available(iOS 26, *)
struct InScene: TargetContentProvidingIntent {
    static let title: LocalizedStringResource = "InScene"
    func perform() async throws -> some IntentResult { .result() }
}

struct Guess: AppIntent, PredictableIntent {
    static let title: LocalizedStringResource = "Guess"
    @Parameter(title: "Text") var text: String
    static var predictionConfiguration: some IntentPredictionConfiguration {
        IntentPrediction(parameters: (\.$text)) { text in DisplayRepresentation(title: "\(text)") }
    }
    func perform() async throws -> some IntentResult { .result() }
}

let constant = "Constant"
let message: LocalizedStringResource = "Message"

struct Migrated: CustomIntentMigratedAppIntent {
    static let title: LocalizedStringResource = "Migrated"
    static let intentClassName = "OldIntent"
    static let persistentIdentifier = "Unused"
    func perform() async throws -> some IntentResult { .result() }
}

struct NotMigrated: CustomIntentMigratedAppIntent {
    static let title: LocalizedStringResource = "NotMigrated"
    static let intentClassName = constant
    func perform() async throws -> some IntentResult { .result() }
}

struct Better: AppIntent {
    static let title: LocalizedStringResource = "Better"
    static let persistentIdentifier = "Best"
    func perform() async throws -> some IntentResult { .result() }
}

struct Deprecated: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "Deprecated"
    func perform() async throws -> some IntentResult { .result() }
}

struct Replaced: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "Replaced"
    static var deprecation: IntentDeprecation<Better> {
        IntentDeprecation(message: "Use another", replacedBy: Better.self)
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct OnlyReplaced: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "OnlyReplaced"
    static var deprecation: IntentDeprecation<Better> {
        IntentDeprecation(replacedBy: Better.self)
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct NotReplaced: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "NotReplaced"
    static var deprecation: IntentDeprecation<Swift.Never> {
        .init(message: "Do not use")
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct WithoutText: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "WithoutText"
    static var deprecation: IntentDeprecation<Migrated> {
        IntentDeprecation(message: message, replacedBy: Migrated.self)
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct Nothing: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "Nothing"
    static var deprecation: IntentDeprecation<Better> {
        IntentDeprecation(message: "Nothing", replacedBy: nil)
    }
    func perform() async throws -> some IntentResult { .result() }
}
