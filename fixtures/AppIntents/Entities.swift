// Entities, their properties, and parameters that have one.
import AppIntents
import CoreSpotlight

enum Size: String, AppEnum {
    case small
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Size"
    static let caseDisplayRepresentations: [Size: DisplayRepresentation] = [.small: "Small"]
}

struct Note: AppEntity {
    static let typeDisplayRepresentation = TypeDisplayRepresentation(
        name: "Note", numericFormat: "\(placeholder: .int) notes", synonyms: ["Memo"])
    static let defaultQuery = Notes()
    let id: String
    let plain = 1
    @Property(title: "Text") var text: String
    @Property(title: "Is done") var isDone: Bool?
    @Property(title: "Size") var size: Size
    @Property(title: "Folder") var folder: Folder?
    @Property(title: "Related") var related: [Note]
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

struct Notes: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
    func suggestedEntities() async throws -> [Note] { [] }
}

struct OldNotes: EntityQuery {
    static let persistentIdentifier = "old.notes"
    static let findIntentDescription: IntentDescription? = IntentDescription(
        "Finds old notes.", categoryName: "Notes", searchKeywords: ["old"])
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
}

struct Folder: AppEntity {
    static let persistentIdentifier = "notes.folder"
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Folder"
    static var defaultQuery: Folders { Folders() }
    let id: Int
    var displayRepresentation: DisplayRepresentation { "Folder" }
}

struct Folders: EntityQuery {
    static let findIntentDescription: IntentDescription? = nil
    func entities(for identifiers: [Int]) async throws -> [Folder] { [] }
}

struct Draft: TransientAppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Draft"
    @Property(title: "Text") var text: String
    var displayRepresentation: DisplayRepresentation { "Draft" }
}

struct Words: DynamicOptionsProvider {
    func results() async throws -> [String] { [] }
}

struct Uses: AppIntent {
    static let title: LocalizedStringResource = "Uses"
    @Parameter(title: "Note") var note: Note
    @Parameter(title: "Maybe") var maybe: Note?
    @Parameter(title: "Notes") var notes: [Note]
    @Parameter(title: "Old", query: OldNotes()) var old: Note
    @Parameter(title: "Olds", query: OldNotes()) var olds: [Note]?
    @Parameter(title: "Folder") var folder: Folder
    @Parameter(title: "Word", optionsProvider: Words()) var word: String
    static var parameterSummary: some ParameterSummary {
        When(\.$maybe, .hasAnyValue) {
            Summary("Use \(\.$note)")
        } otherwise: {
            Summary("Use \(\.$note) in \(\.$folder)")
        }
    }
    func perform() async throws -> some ReturnsValue<[Note]> { .result(value: notes) }
}

struct MakesDraft: AppIntent {
    static let title: LocalizedStringResource = "Makes a draft"
    func perform() async throws -> some ReturnsValue<Draft> { .result(value: Draft()) }
}

// The system gives this one a query.
struct Code: AppEntity, RawRepresentable {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Code"
    let rawValue: String
    var id: String { rawValue }
    var displayRepresentation: DisplayRepresentation { "Code" }
}

protocol FoundByMarks: AppEntity where ID == String {}

extension FoundByMarks {
    static var defaultQuery: Marks { Marks() }
}

struct Mark: FoundByMarks {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Mark"
    let id: String
    var displayRepresentation: DisplayRepresentation { "Mark" }
}

struct Marks: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Mark] { [] }
}

struct Tag: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Tag"
    let id: String
    var displayRepresentation: DisplayRepresentation { "Tag" }
}

extension Tag {
    static var defaultQuery: Tags { Tags() }
}

struct Tags: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Tag] { [] }
}

struct UsesOtherQueries: AppIntent {
    static let title: LocalizedStringResource = "Uses other queries"
    @Parameter(title: "Draft") var draft: Draft
    @Parameter(title: "Drafts") var drafts: [Draft]?
    @Parameter(title: "Code") var code: Code
    @Parameter(title: "Mark") var mark: Mark
    @Parameter(title: "Tag") var tag: Tag
    func perform() async throws -> some IntentResult { .result() }
}
