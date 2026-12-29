import AppIntents
import Library

@available(iOS 18.0, *)
@AppIntent(schema: .photos.createAlbum)
struct CreateAlbum {
    var name: String
    func perform() async throws -> some ReturnsValue<Album?> { .result(value: nil) }
}

@available(iOS 18.0, *)
@AppIntent(schema: .photos.updateAlbum)
struct UpdateAlbum {
    var target: Album
    var name: AlbumType?
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppEntity(schema: .audio.playlist)
struct Playlist {
    static let defaultQuery = Playlists()
    let id: String
    var title: Kind
    var owner: Owner?
    var createdByMe: Bool?
    var curatedForMe: Bool?
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

@available(iOS 27.0, *)
struct Playlists: EntityStringQuery {
    func entities(matching string: String) async throws -> [Playlist] { [] }
    func entities(for identifiers: [String]) async throws -> [Playlist] { [] }
}

@available(iOS 27.0, *)
@AppEntity(schema: .audio.playlist)
struct OtherPlaylist {
    static let defaultQuery = OtherPlaylists()
    let id: String
    var title: String
    var owner: OwnerOrKind?
    var createdByMe: Bool?
    var curatedForMe: Bool?
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

@available(iOS 27.0, *)
struct OtherPlaylists: EntityStringQuery {
    func entities(matching string: String) async throws -> [OtherPlaylist] { [] }
    func entities(for identifiers: [String]) async throws -> [OtherPlaylist] { [] }
}

@available(iOS 27.0, *)
@AppIntent(schema: .calendar.updateEvent)
struct UpdateEvent {
    var attendees: [IntentPerson]?
    var location: Owner?
    func perform() async throws -> some IntentResult { .result() }
}
