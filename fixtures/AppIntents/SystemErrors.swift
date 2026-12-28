import AppIntents

struct Note: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
    static let defaultQuery = NoteQuery()
    var id: String
    var displayRepresentation: DisplayRepresentation { "Text" }
}

struct NoteQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
}

struct Page: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Page"
    static let defaultQuery = PageQuery()
    var id: String
    var displayRepresentation: DisplayRepresentation { "Text" }
}

struct PageQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Page] { [] }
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

struct Shelf: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Shelf"
    static let defaultQuery = ShelfQuery()
    var id: String
    var displayRepresentation: DisplayRepresentation { "Text" }
}

struct ShelfQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Shelf] { [] }
}

struct AskingWidget: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "AskingWidget"
    @Parameter(title: "Place") var place: String
}

struct AskingControl: ControlConfigurationIntent {
    static let title: LocalizedStringResource = "AskingControl"
    @Parameter(title: "Count") var count: Int
}

struct AskingFocus: SetFocusFilterIntent {
    static let title: LocalizedStringResource = "AskingFocus"
    @Parameter(title: "Ison") var isOn: Bool
    var displayRepresentation: DisplayRepresentation { "Focus" }
    func perform() async throws -> some IntentResult { .result() }
}

struct HiddenCamera: CameraCaptureIntent {
    static let title: LocalizedStringResource = "HiddenCamera"
    static let openAppWhenRun = false
    func perform() async throws -> some IntentResult { .result() }
}

struct HiddenVideo: PlayVideoIntent {
    static let title: LocalizedStringResource = "HiddenVideo"
    static let openAppWhenRun = false
    static let supportedCategories: [VideoCategory] = []
    @Parameter(title: "Term") var term: String
    func perform() async throws -> some IntentResult { .result() }
}

struct HiddenSearch: ShowInAppSearchResultsIntent {
    static let title: LocalizedStringResource = "HiddenSearch"
    static let openAppWhenRun = false
    static let searchScopes: [StringSearchScope] = []
    @Parameter(title: "Criteria") var criteria: StringSearchCriteria
    func perform() async throws -> some IntentResult { .result() }
}

struct OpenPage: OpenIntent {
    static let title: LocalizedStringResource = "OpenPage"
    @Parameter(title: "Target") var target: Page
    @Parameter(title: "Zoom", default: 1) var zoom: Int
    func perform() async throws -> some IntentResult { .result() }
}

struct FindMore: ShowInAppSearchResultsIntent {
    static let title: LocalizedStringResource = "FindMore"
    static let searchScopes: [StringSearchScope] = []
    @Parameter(title: "Criteria") var criteria: StringSearchCriteria
    @Parameter(title: "Place", default: "Here") var place: String
    func perform() async throws -> some IntentResult { .result() }
}

struct UnknownScopes: ShowInAppSearchResultsIntent {
    static let title: LocalizedStringResource = "UnknownScopes"
    static var searchScopes: [StringSearchScope] { allScopes }
    @Parameter(title: "Criteria") var criteria: StringSearchCriteria
    func perform() async throws -> some IntentResult { .result() }
}

let allScopes: [StringSearchScope] = [.tv]

struct OpenOne: OpenIntent {
    static let title: LocalizedStringResource = "OpenOne"
    @Parameter(title: "Target") var target: Note
    func perform() async throws -> some IntentResult { .result() }
}

struct OpenAnother: OpenIntent {
    static let title: LocalizedStringResource = "OpenAnother"
    @Parameter(title: "Target") var target: Note
    func perform() async throws -> some IntentResult { .result() }
}

struct OpenThird: OpenIntent {
    static let title: LocalizedStringResource = "OpenThird"
    @Parameter(title: "Target") var target: Note
    func perform() async throws -> some IntentResult { .result() }
}

struct OpenShelf: OpenIntent {
    static let title: LocalizedStringResource = "OpenShelf"
    @Parameter(title: "Target") var target: Shelf
    func perform() async throws -> some IntentResult { .result() }
}

struct OpenTheShelf: OpenIntent {
    static let title: LocalizedStringResource = "OpenTheShelf"
    @Parameter(title: "Target") var target: Shelf
    func perform() async throws -> some IntentResult { .result() }
}

let size: IntentCollectionSize = 2
let family = IntentWidgetFamily.systemLarge

struct UnknownSize: AppIntent {
    static let title: LocalizedStringResource = "UnknownSize"
    @Parameter(title: "Notes", size: size) var notes: [Note]
    func perform() async throws -> some IntentResult { .result() }
}

struct UnknownSizeOfFamily: AppIntent {
    static let title: LocalizedStringResource = "UnknownSizeOfFamily"
    @Parameter(title: "Notes", size: [.systemSmall: size]) var notes: [Note]
    func perform() async throws -> some IntentResult { .result() }
}

struct Hexadecimal: AppIntent {
    static let title: LocalizedStringResource = "Hexadecimal"
    @Parameter(title: "Notes", size: 0x3) var notes: [Note]
    func perform() async throws -> some IntentResult { .result() }
}

struct OtherSize: AppIntent {
    static let title: LocalizedStringResource = "OtherSize"
    @Parameter(title: "Notes", size: IntentCollectionSize(integerLiteral: 3)) var notes: [Note]
    func perform() async throws -> some IntentResult { .result() }
}

struct UnknownFamily: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "UnknownFamily"
    static var parameterSummary: some ParameterSummary {
        When(widgetFamily: .equalTo, family) {
            Summary("One")
        } otherwise: {
            Summary("Two")
        }
    }
}

struct UnknownDeprecation: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "UnknownDeprecation"
    static var deprecation: IntentDeprecation<OpenPage> { makeDeprecation() }
    func perform() async throws -> some IntentResult { .result() }
}

func makeDeprecation() -> IntentDeprecation<OpenPage> { IntentDeprecation(replacedBy: OpenPage.self) }

struct DeprecatedWithTable: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "DeprecatedWithTable"
    static var deprecation: IntentDeprecation<OpenPage> {
        IntentDeprecation(message: LocalizedStringResource("Text", table: "Table"), replacedBy: OpenPage.self)
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct PlainTarget: OpenIntent {
    static let title: LocalizedStringResource = "PlainTarget"
    var target: Folder
    init() { fatalError() }
    func perform() async throws -> some IntentResult { .result() }
}

struct PlainEntities: DeleteIntent {
    static let title: LocalizedStringResource = "PlainEntities"
    var entities: [Page]
    init() { fatalError() }
    func perform() async throws -> some IntentResult { .result() }
}

struct OtherWrapper: SetValueIntent {
    static let title: LocalizedStringResource = "OtherWrapper"
    @AppDependency var value: Bool
    init() {}
    func perform() async throws -> some IntentResult { .result() }
}

struct PlainValue: SetValueIntent {
    static let title: LocalizedStringResource = "PlainValue"
    var value: Bool
    init() { fatalError() }
    func perform() async throws -> some IntentResult { .result() }
}

struct FirstFocus: SetFocusFilterIntent {
    static let title: LocalizedStringResource = "FirstFocus"
    var displayRepresentation: DisplayRepresentation { "Focus" }
    func perform() async throws -> some IntentResult { .result() }
}

struct SecondFocus: SetFocusFilterIntent {
    static let title: LocalizedStringResource = "SecondFocus"
    var displayRepresentation: DisplayRepresentation { "Focus" }
    func perform() async throws -> some IntentResult { .result() }
}

struct ReplacedByOther: DeprecatedAppIntent {
    static let title: LocalizedStringResource = "ReplacedByOther"
    static let deprecation = IntentDeprecation(replacedBy: OpenURLIntent.self)
    func perform() async throws -> some IntentResult { .result() }
}
