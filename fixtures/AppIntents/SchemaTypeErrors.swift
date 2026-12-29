import AppIntents
import CoreLocation
import GeoToolbox

// MARK: - Types that others use

@AppEntity(schema: .photos.album)
struct Album {
    static let defaultQuery = Albums()
    let id: String
    var name: String
    // Wrong: a list for one value, and another enum.
    var creationDate: [Date]?
    var albumType: Rating
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

struct Albums: EntityStringQuery {
    func entities(matching string: String) async throws -> [Album] { [] }
    func entities(for identifiers: [String]) async throws -> [Album] { [] }
}

@AppEnum(schema: .audio.affinityState)
enum Rating: String {
    case like, dislike, unset
    static let caseDisplayRepresentations: [Rating: DisplayRepresentation] = [
        .like: "Like", .dislike: "Dislike", .unset: "None",
    ]
}

@AppEnum(schema: .reminders.listType)
enum ListType: String {
    case standard
    static let caseDisplayRepresentations: [ListType: DisplayRepresentation] = [.standard: "List"]
}

struct Note: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
    static let persistentIdentifier = "OwnNote"
    static let defaultQuery = Notes()
    let id: String
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

struct Notes: EntityStringQuery {
    func entities(matching string: String) async throws -> [Note] { [] }
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
}

// MARK: - Unions

@UnionValue enum Owner {
    case person(IntentPerson)
    case name(String)
}

@UnionValue enum OwnerOrMore {
    case name(String)
    case notes([Note])
    case length(Measurement<UnitLength>)
}

@UnionValue enum Place {
    case mark(CLPlacemark)
}

@AppEntity(schema: .audio.playlist)
struct Playlist {
    static let defaultQuery = Playlists()
    let id: String
    var title: String?
    var owner: OwnerOrMore?
    var createdByMe: Bool
    var curatedForMe: Int
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

struct Playlists: EntityStringQuery {
    func entities(matching string: String) async throws -> [Playlist] { [] }
    func entities(for identifiers: [String]) async throws -> [Playlist] { [] }
}

// MARK: - Parameters

@AppIntent(schema: .calendar.updateEvent)
struct UpdateEvent {
    var attendees: IntentPerson?
    var calendar: Album?
    var endDate: DateComponents?
    var event: [Note]
    var isAllDay: Bool?
    var location: Place?
    var note: AttributedString?
    var recurrence: Duration?
    var span: Rating?
    var startDate: Date?
    var title: String?
    func perform() async throws -> some ReturnsValue<Note> { .result(value: Note(id: "")) }
}

@AppIntent(schema: .reminders.createReminder)
struct CreateReminder {
    var dueDate: DateComponents?
    var images: [IntentFile]
    var isFlagged: Bool?
    var list: Note?
    var locationTrigger: Owner?
    var note: String?
    var recurrence: Calendar.RecurrenceRule?
    var section: String?
    var tags: [String]
    var title: String
    var urls: Set<URL>
    func perform() async throws -> some IntentResult & ProvidesDialog { .result(dialog: "Done") }
}

@AppIntent(schema: .messages.draftMessage)
struct DraftMessage {
    var attachments: [IntentFile]
    var audioMessage: IntentFile?
    var content: String?
    var destination: Owner?
    var links: URL
    var locations: [CLPlacemark]
    var scheduledDate: Date?
    var subject: AttributedString?
    func perform() async throws -> some IntentResult { .result() }
}

@AppIntent(schema: .clock.createTimer)
struct CreateTimer {
    var duration: Measurement<UnitDuration>
    var isSleepTimer: Bool
    var label: String?
    func perform() async throws -> some ReturnsValue<[Note]> { .result(value: []) }
}

// The older macro has the same rules.
@AssistantIntent(schema: .photos.setExposure)
struct SetExposure {
    var target: [Note]
    var value: Int?
    func perform() async throws -> some IntentResult { .result() }
}

@AssistantIntent(schema: .photos.duplicateAssets)
struct DuplicateAssets {
    var entities: Set<String>
    func perform() async throws -> some ReturnsValue<[Note]> { .result(value: []) }
}

// MARK: - More parameters than the schema has

@AppIntent(schema: .photos.createAlbum)
struct CreateAlbum {
    var name: String
    @Parameter(title: "Optional") var optional: Int?
    @Parameter(title: "Needed") var needed: Int
    @Parameter(title: "Default", default: 5) var hasDefault: Int
    @Dependency var store: String
    func perform() async throws -> some ReturnsValue<Album?> { .result(value: nil) }
}

// Only the types that have what the schema needs count here. What perform() returns does not matter.
@AppIntent(schema: .photos.createAlbum)
struct MakeAlbum {
    var name: String
    func perform() async throws -> some IntentResult { .result() }
}

@AppIntent(schema: .photos.createAlbum)
struct AddAlbum {
    var name: String
    func perform() async throws -> some ReturnsValue<[Album]> { .result(value: []) }
}

@AppIntent(schema: .photos.createAlbum)
struct WrongAlbum {
    var name: Int
    func perform() async throws -> some ReturnsValue<Album?> { .result(value: nil) }
}

// A result whose type is written in full, a right one and a wrong one.
@AppIntent(schema: .photos.createAlbum)
struct FullAlbum {
    var name: String
    func perform() async throws -> IntentResultContainer<Album, Never, Never, IntentDialog> {
        fatalError()
    }
}

@AppIntent(schema: .photos.createAlbum)
struct FullText {
    var name: String
    func perform() async throws -> IntentResultContainer<String, Never, Never, Never> {
        .result(value: "")
    }
}
