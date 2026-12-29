// The names in a type with a schema.
import AppIntents

// An enum with the cases of its schema does not need a name for them.
@available(iOS 27.0, *)
@AppEnum(schema: .clock.timerState)
enum TimerState: String {
    case firing, paused, running, undefined
    static let caseDisplayRepresentations: [TimerState: DisplayRepresentation] = [
        .paused: "Paused"
    ]
}

// The title of a property with a getter does not count, also when the compiler does not know it.
@available(iOS 26.0, *)
@AppEntity(schema: .photos.album)
struct Album {
    static let defaultQuery = Albums()
    let id: String
    @ComputedProperty(title: titleOfAlbum()) var name: String { "" }
    @DeferredProperty(title: "Date") var creationDate: Date? { get async throws { nil } }
    var albumType: AlbumType
    @ComputedProperty(title: "Size") var size: Int { 0 }
    @ComputedProperty var place: String { "" }
    @Property(title: "Note") var note: String
    var displayRepresentation: DisplayRepresentation { "Album" }
}

@available(iOS 26.0, *)
func titleOfAlbum() -> LocalizedStringResource { "Name" }

@available(iOS 26.0, *)
struct Albums: EntityStringQuery {
    func entities(for identifiers: [String]) async throws -> [Album] { [] }
    func entities(matching string: String) async throws -> [Album] { [] }
}

@available(iOS 18.0, *)
@AppEnum(schema: .photos.albumType)
enum AlbumType: String {
    case custom, favorites
    static let caseDisplayRepresentations: [AlbumType: DisplayRepresentation] = [
        .custom: "Custom", .favorites: "Favorites",
    ]
}
