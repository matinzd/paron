// The types of the system that need a new iOS.
import AppIntents
import CoreLocation
import GeoToolbox
import LinkPresentation
import UniformTypeIdentifiers

extension Duration {
    static let second = Duration.seconds(1)
    static func hours(_ number: Int) -> Duration { .seconds(number * 3600) }
}

func makeDuration() -> Duration { .second }
let duration = makeDuration()

struct Wait: AppIntent {
    static let title: LocalizedStringResource = "Wait"
    @Parameter(title: "Time") var time: Duration
    @Parameter(title: "Times", defaultUnit: .hours) var times: [Duration]?
    @Parameter(title: "Unit", defaultUnit: .picoseconds) var unit: Duration
    @Parameter(title: "Seconds", default: .seconds(5), defaultUnit: .seconds) var seconds: Duration
    @Parameter(title: "Milli", default: .milliseconds(1.5)) var milli: Duration
    @Parameter(title: "Micro", default: Duration.microseconds(-0x10)) var micro: Duration?
    @Parameter(title: "Nano", default: .nanoseconds(5)) var nano: Duration
    @Parameter(title: "Parts", default: Duration(secondsComponent: 5, attosecondsComponent: 7)) var parts: Duration
    @Parameter(title: "Zero", default: .zero) var zero: Duration
    @Parameter(title: "Own", default: .second) var own: Duration
    @Parameter(title: "Hours", default: .hours(1)) var hours: Duration
    @Parameter(title: "Made", default: makeDuration()) var made: Duration
    @Parameter(title: "Known", default: duration) var known: Duration
    @Parameter(title: "List", default: [.seconds(5)]) var list: [Duration]
    @Parameter(title: "None", default: []) var none: [Duration]
    func perform() async throws -> some IntentResult { .result() }
}

struct Share: AppIntent {
    static let title: LocalizedStringResource = "Share"
    @Parameter(title: "Image", supportedContentTypes: [.image, .pdf, .image]) var image: IntentFile
    @Parameter(title: "Own", default: [], supportedContentTypes: [UTType("com.example.note")!, UTType(exportedAs: "com.example.a"), UTType(importedAs: "com.example.b")]) var own: [IntentFile]
    @Parameter(title: "Other", supportedContentTypes: [UTType(filenameExtension: "txt")!]) var other: IntentFile?
    @Parameter(title: "Anything", supportedContentTypes: []) var anything: IntentFile
    @Parameter(title: "Mail", mode: .email) var mail: IntentPerson
    @Parameter(title: "Group", default: nil, mode: .emailOrPhone, size: 3) var group: [IntentPerson]?
    @Parameter(title: "Nobody", default: []) var nobody: [IntentPerson]
    @Parameter(title: "Someone", default: IntentPerson(identifier: .unknown, name: .displayName("A"), handle: nil), mode: .contact) var someone: IntentPerson
    @Parameter(title: "Phone", mode: .phone) var phone: IntentPerson
    func perform() async throws -> some IntentResult { .result() }
}

struct Plan: AppIntent {
    static let title: LocalizedStringResource = "Plan"
    @Parameter(title: "Name") var name: PersonNameComponents
    @Parameter(title: "Author", default: PersonNameComponents(givenName: "A")) var author: PersonNameComponents
    @Parameter(title: "Rule") var rule: Calendar.RecurrenceRule
    @Parameter(title: "Daily", default: .daily(calendar: .current)) var daily: Calendar.RecurrenceRule
    @Parameter(title: "Rules", default: []) var rules: [Calendar.RecurrenceRule]
    @Parameter(title: "Place") var place: PlaceDescriptor
    @Parameter(title: "Places", default: []) var places: [PlaceDescriptor]
    @Parameter(title: "Home", default: PlaceDescriptor(representations: [], commonName: "Home")) var home: PlaceDescriptor
    @Parameter(title: "Link") var link: LinkMetadata
    @Parameter(title: "Links") var links: [LinkMetadata]?
    func perform() async throws -> some IntentResult { .result() }
}

struct Document: FileEntity, IndexedEntity, URLRepresentableEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Document"
    static let supportedContentTypes: [UTType] = [
        .pdf, .image, UTType("com.example.note")!, UTType("public.image")!,
    ]
    static let defaultQuery = Documents()
    static var urlRepresentation: URLRepresentation { "https://example.com/\(.id)" }
    let id: FileEntityIdentifier
    var displayRepresentation: DisplayRepresentation { "Document" }
    @Property(title: "File") var file: IntentFile
    @Property(title: "Text") var text: AttributedString?
    @Property(title: "People") var people: [IntentPerson]
    @Property(title: "Length") var length: Duration
    @Property(title: "Tags") var tags: Set<String>
    @Property(title: "Place") var place: PlaceDescriptor?
}

struct Documents: EntityQuery {
    func entities(for identifiers: [FileEntityIdentifier]) async throws -> [Document] { [] }
}

struct Nothing: FileEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Nothing"
    static var supportedContentTypes: [UTType] { [] }
    static let defaultQuery = Nothings()
    let id: FileEntityIdentifier
    var displayRepresentation: DisplayRepresentation { "Nothing" }
}

struct Nothings: EntityQuery {
    func entities(for identifiers: [FileEntityIdentifier]) async throws -> [Nothing] { [] }
}

struct Note: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
    static let defaultQuery = Notes()
    static let first = Note(id: "1")
    let id: String
    var displayRepresentation: DisplayRepresentation { "Note" }
}

struct Notes: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
}

struct ReadNotes: AppIntent {
    static let title: LocalizedStringResource = "ReadNotes"
    @Parameter(title: "Note", default: .first) var note: Note
    @Parameter(title: "Some", default: [Note(id: "2")]) var some: [Note]
    func perform() async throws -> some IntentResult { .result() }
}

@UnionValue enum Attachment {
    case file(IntentFile), text(AttributedString), person(IntentPerson), length(Duration)
    case files([IntentFile]), names(Set<String>), document(Document)
}

struct Attach: AppIntent {
    static let title: LocalizedStringResource = "Attach"
    @Parameter(title: "Attachment") var attachment: Attachment
    @Parameter(title: "Document", supportedContentTypes: [.pdf]) var document: Document
    @Parameter(title: "Documents") var documents: [Document]
    func perform() async throws -> some IntentResult { .result() }
}

struct Lengths: AppIntent {
    static let title: LocalizedStringResource = "Lengths"
    func perform() async throws -> some ReturnsValue<[Duration]?> { .result(value: []) }
}
