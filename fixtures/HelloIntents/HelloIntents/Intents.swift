import AppIntents
import Moods
import Quotes
import UniformTypeIdentifiers

enum Tone: String, AppEnum {
    case plain, loud
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Tone"
    static let caseDisplayRepresentations: [Tone: DisplayRepresentation] = [
        .plain: "Plain",
        .loud: DisplayRepresentation(
            title: "Loud", subtitle: "In capitals", image: .init(systemName: "speaker.wave.3")),
    ]
}

enum Store {
    static var lines: [String] {
        get { (UserDefaults.standard.string(forKey: "notes") ?? "").split(separator: "\n").map(String.init) }
        set { UserDefaults.standard.set(newValue.joined(separator: "\n"), forKey: "notes") }
    }
}

/// A line of the notes, with its number.
struct Note: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
    static let defaultQuery = Notes()

    let id: Int
    @Property(title: "Text") var text: String
    @Property(title: "Length") var length: Int

    var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(text)", subtitle: "Line \(id)")
    }

    init(id: Int, text: String) {
        self.id = id
        self.text = text
        length = text.count
    }

    static var all: [Note] {
        Store.lines.enumerated().map { Note(id: $0.offset + 1, text: $0.element) }
    }
}

struct Notes: EntityPropertyQuery, EntityStringQuery {
    static let properties = QueryProperties {
        Property(\Note.$text) {
            ContainsComparator { text in { @Sendable in $0.text.contains(text) } }
            EqualToComparator { text in { @Sendable in $0.text == text } }
        }
        Property(\Note.$length) {
            GreaterThanComparator { length in { @Sendable in $0.length > length } }
        }
    }
    static let sortingOptions = SortingOptions { SortableBy(\Note.$text) }

    func entities(for identifiers: [Int]) async throws -> [Note] {
        Note.all.filter { identifiers.contains($0.id) }
    }

    func entities(matching string: String) async throws -> [Note] {
        Note.all.filter { $0.text.localizedCaseInsensitiveContains(string) }
    }

    func suggestedEntities() async throws -> [Note] { Note.all }

    func entities(
        matching comparators: [@Sendable (Note) -> Bool], mode: ComparatorMode,
        sortedBy: [Sort<Note>], limit: Int?
    ) async throws -> [Note] {
        var found = Note.all.filter { note in
            mode == .and ? comparators.allSatisfy { $0(note) } : comparators.contains { $0(note) }
        }
        if let sort = sortedBy.first {
            found.sort { sort.order == .ascending ? $0.text < $1.text : $0.text > $1.text }
        }
        return Array(found.prefix(limit ?? found.count))
    }
}

struct RemoveNote: AppIntent {
    static let title: LocalizedStringResource = "Remove a Note"

    @Parameter(title: "Note") var note: Note

    static var parameterSummary: some ParameterSummary { Summary("Remove \(\.$note)") }

    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        Store.lines.remove(at: note.id - 1)
        return .result(value: note.text)
    }
}

struct AddNote: AppIntent {
    static let title: LocalizedStringResource = "Add a Note"
    static let description = IntentDescription("Adds a line to the notes.", categoryName: "Notes")

    @Parameter(title: "Text", default: "Hello") var text: String
    @Parameter(title: "Times", default: 2, inclusiveRange: (1, 5)) var times: Int
    @Parameter(title: "Tone", default: .plain) var tone: Tone

    static var parameterSummary: some ParameterSummary {
        When(\.$tone, .equalTo, .loud) {
            Summary("Shout \(\.$text) in a \(\.$tone) tone") { \.$times }
        } otherwise: {
            Summary("Add \(\.$text) in a \(\.$tone) tone") { \.$times }
        }
    }

    func perform() async throws -> some IntentResult & ReturnsValue<Int> & ProvidesDialog {
        Store.lines += Array(repeating: tone == .loud ? text.uppercased() : text, count: times)
        let count = Store.lines.count
        return .result(value: count, dialog: "There are \(count) notes")
    }
}

struct OpenNote: OpenIntent {
    static let title: LocalizedStringResource = "Open a Note"

    @Parameter(title: "Note") var target: Note

    func perform() async throws -> some IntentResult {
        UserDefaults.standard.set(target.text, forKey: "opened")
        return .result()
    }
}

struct ShowNotes: AppIntent {
    static let title: LocalizedStringResource = "Show the Notes"
    static let openAppWhenRun = true

    func perform() async throws -> some IntentResult { .result() }
}

/// A new line is a text or a number.
@available(iOS 27.0, *)
@UnionValue enum Line {
    case text(String), number(Int)
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Line"
    static let caseDisplayRepresentations: [LineCases: DisplayRepresentation] = [
        .text: "Some Text", .number: "A Number",
    ]
}

/// What the notes are like now. Shortcuts reads each property when it needs it.
@available(iOS 27.0, *)
struct Statistics: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Statistics"
    static let defaultQuery = StatisticsQuery()

    var id: String { "all" }
    @ComputedProperty(title: "Number of Lines") var count: Int { Store.lines.count }
    @DeferredProperty(title: "Longest Line") var longest: String {
        get async throws { Store.lines.max { $0.count < $1.count } ?? "" }
    }

    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(count) lines") }
}

@available(iOS 27.0, *)
struct StatisticsQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Statistics] {
        identifiers.map { _ in Statistics() }
    }
}

@available(iOS 27.0, *)
struct AddLine: AppIntent {
    static let title: LocalizedStringResource = "Add a Line"

    @Parameter(title: "Line") var line: Line

    static var parameterSummary: some ParameterSummary { Summary("Add \(\.$line)") }

    func perform() async throws -> some IntentResult & ReturnsValue<Statistics> {
        switch line {
        case .text(let text): Store.lines.append(text)
        case .number(let number): Store.lines.append("No. \(number)")
        }
        return .result(value: Statistics())
    }
}

// MARK: - Types with one of Apple's schemas, so that Siri knows what they are

@available(iOS 27.0, *)
@AppIntent(schema: .system.searchInApp)
struct SearchNotes {
    static let searchScopes: [StringSearchScope] = [.general]
    var criteria: StringSearchCriteria

    func perform() async throws -> some IntentResult {
        UserDefaults.standard.set("the search for \(criteria.term)", forKey: "opened")
        return .result()
    }
}

/// All notes that start with the same letter.
@available(iOS 27.0, *)
@AppEntity(schema: .notes.folder)
struct Folder {
    static let defaultQuery = Folders()

    let id: String
    var name: String
    var account: Account?
    var parentFolder: Folder? { nil }

    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }

    init(id: String) {
        self.id = id
        name = "Notes with \(id)"
        account = Account()
    }

    static var all: [Folder] {
        Set(Store.lines.compactMap { $0.first?.uppercased() }).sorted().map(Folder.init)
    }
}

@available(iOS 27.0, *)
struct Folders: EntityStringQuery {
    func entities(for identifiers: [String]) async throws -> [Folder] { identifiers.map(Folder.init) }
    func entities(matching string: String) async throws -> [Folder] {
        Folder.all.filter { $0.name.localizedCaseInsensitiveContains(string) }
    }
    func suggestedEntities() async throws -> [Folder] { Folder.all }
}

@available(iOS 27.0, *)
@AppEntity(schema: .notes.account)
struct Account {
    static let defaultQuery = Accounts()

    var id: String { "local" }
    var name: String { "On This Device" }

    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

@available(iOS 27.0, *)
struct Accounts: EntityStringQuery {
    func entities(for identifiers: [String]) async throws -> [Account] { identifiers.map { _ in Account() } }
    func entities(matching string: String) async throws -> [Account] { [Account()] }
    func suggestedEntities() async throws -> [Account] { [Account()] }
}

@available(iOS 27.0, *)
@AppIntent(schema: .system.open)
struct OpenFolder {
    static let title: LocalizedStringResource = "Open a Folder"
    var target: Folder

    func perform() async throws -> some IntentResult {
        UserDefaults.standard.set(target.name, forKey: "opened")
        return .result()
    }
}

// MARK: - Values that other apps have too: a file, a day, a duration and a length

@available(iOS 27.0, *)
struct ExportNotes: AppIntent {
    static let title: LocalizedStringResource = "Export the Notes"

    func perform() async throws -> some IntentResult & ReturnsValue<IntentFile> {
        let text = Store.lines.joined(separator: "\n")
        return .result(value: IntentFile(data: Data(text.utf8), filename: "Notes.txt", type: .plainText))
    }
}

@available(iOS 27.0, *)
struct ImportNotes: AppIntent {
    static let title: LocalizedStringResource = "Import Notes"

    @Parameter(
        title: "File", supportedContentTypes: [.plainText],
        inputConnectionBehavior: .connectToPreviousIntentResult)
    var file: IntentFile
    @Parameter(title: "Day", kind: .date) var day: DateComponents?
    @Parameter(title: "Reading Time", default: .seconds(30), defaultUnit: .seconds) var time: Duration

    static var parameterSummary: some ParameterSummary {
        Summary("Import \(\.$file) to read in \(\.$time)") { \.$day }
    }

    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        let lines = String(decoding: file.data, as: UTF8.self).split(separator: "\n").map(String.init)
        Store.lines += lines
        let year = day?.year.map { " from \($0)" } ?? ""
        let text = "\(lines.count) notes\(year) to read in \(time.formatted(.units()))"
        UserDefaults.standard.set(text, forKey: "opened")
        return .result(value: text)
    }
}

struct AddWalk: AppIntent {
    static let title: LocalizedStringResource = "Add a Walk"

    @Parameter(title: "Distance", defaultValue: 5, defaultUnit: .kilometers, supportsNegativeNumbers: false)
    var distance: Measurement<UnitLength>

    static var parameterSummary: some ParameterSummary { Summary("Add a walk of \(\.$distance)") }

    func perform() async throws -> some IntentResult & ReturnsValue<Measurement<UnitLength>> {
        let meters = distance.converted(to: .meters)
        Store.lines.append("A walk of \(Int(meters.value)) m")
        return .result(value: meters)
    }
}

/// It names the other modules with intents.
struct NotesPackage: AppIntentsPackage {
    static var includedPackages: [any AppIntentsPackage.Type] { [MoodsPackage.self, QuotesPackage.self] }
}

/// A parameter with a type of each other module.
struct AddQuote: AppIntent {
    static let title: LocalizedStringResource = "Add a Quote"

    @Parameter(title: "Topic", default: .work) var topic: Topic
    @Parameter(title: "Mood") var mood: Mood

    func perform() async throws -> some IntentResult {
        Store.lines.append("\(mood.id): \(topic.rawValue)")
        return .result()
    }
}

struct NotesShortcuts: AppShortcutsProvider {
    static let shortcutTileColor = ShortcutTileColor.teal

    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: ShowNotes(),
            phrases: ["Show the notes in \(.applicationName)", "Open \(.applicationName)"],
            shortTitle: "Show Notes", systemImageName: "list.bullet")
        AppShortcut(
            intent: AddNote(),
            phrases: ["Add a note to \(.applicationName)", "Add a \(\.$tone) note to \(.applicationName)"],
            shortTitle: "Add a Note", systemImageName: "plus.bubble")
        AppShortcut(
            intent: GetQuote(), phrases: ["Get a quote in \(.applicationName)"],
            shortTitle: "Get a Quote", systemImageName: "quote.bubble")
    }
}
