import AppIntents

let hidden: TypeDisplayRepresentation = "Hidden"
var made: Album { fatalError() }

// The values of the cases count, and not their names. One more is fine.
enum Outer {
    @available(iOS 27.0, *)
    @AppEnum(schema: .audio.affinityState)
    enum Rating: String {
        case like = "dislike"
        case unset, love
        static let caseDisplayRepresentations: [Rating: DisplayRepresentation] = [
            .like: "Like", .unset: "None", .love: "Love",
        ]
    }
}

@AppEntity(schema: .photos.album)
struct Album {
    static let defaultQuery = Albums()
    let id: String
    var name: String
    var note: String?
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

struct Albums: EntityStringQuery {
    func entities(matching string: String) async throws -> [Album] { [] }
    func entities(for identifiers: [String]) async throws -> [Album] { [] }
}

// Another mistake does not hide the missing property.
@AssistantEntity(schema: .photos.recognizedPerson)
struct Person {
    static let defaultQuery = People()
    static var typeDisplayRepresentation: TypeDisplayRepresentation { hidden }
    let id: String
    var isFavorite: Bool
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

struct People: EntityStringQuery {
    func entities(matching string: String) async throws -> [Person] { [] }
    func entities(for identifiers: [String]) async throws -> [Person] { [] }
}

@AppIntent(schema: .photos.addAssetsToAlbum)
struct AddToAlbum {
    static var openAppWhenRun: Bool { made.name.isEmpty }
    var album: Album
    func perform() async throws -> some IntentResult { .result() }
}

@AssistantIntent(schema: .photos.updateAlbum)
struct RenameAlbum {
    static var isAssistantOnly: Bool { made.name.isEmpty }
    var target: Album
    func perform() async throws -> some IntentResult { .result() }
}

// Each schema is for one type of the app.
enum First {
    @AppIntent(schema: .photos.createAlbum)
    struct NewAlbum {
        var name: String
        func perform() async throws -> some ReturnsValue<Album> { .result(value: made) }
    }
}

@AssistantIntent(schema: .photos.createAlbum)
struct CreateAlbum {
    var name: String
    func perform() async throws -> some ReturnsValue<Album> { .result(value: made) }
}

// Its other mistake does not take it out of the list.
@AppIntent(schema: .photos.createAlbum)
struct MakeAlbum {
    static var isDiscoverable: Bool { made.name.isEmpty }
    var name: String
    func perform() async throws -> some ReturnsValue<Album> { .result(value: made) }
}

// This one misses a parameter, so it does not count.
@AppIntent(schema: .photos.createAlbum)
struct Unfinished {
    func perform() async throws -> some ReturnsValue<Album> { .result(value: made) }
}

@AppEnum(schema: .photos.albumType)
enum AlbumType: String {
    case custom
    static let caseDisplayRepresentations: [AlbumType: DisplayRepresentation] = [.custom: "Mine"]
}

@AppEnum(schema: .photos.albumType)
enum OtherType: String {
    case other
    static let caseDisplayRepresentations: [OtherType: DisplayRepresentation] = [.other: "Other"]
}

@available(iOS 27.0, *)
@AppEntity(schema: .notes.account)
struct Account {
    static let defaultQuery = Accounts()
    let id: String
    var name: String
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

@available(iOS 27.0, *)
struct Accounts: EntityStringQuery {
    func entities(matching string: String) async throws -> [Account] { [] }
    func entities(for identifiers: [String]) async throws -> [Account] { [] }
}

@available(iOS 27.0, *)
@AppEntity(schema: .notes.account)
struct Login {
    static let defaultQuery = Logins()
    let id: String
    var name: String
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

@available(iOS 27.0, *)
struct Logins: EntityStringQuery {
    func entities(matching string: String) async throws -> [Login] { [] }
    func entities(for identifiers: [String]) async throws -> [Login] { [] }
}

// The messages have the identifier of a type, which can be another name than the one in the code.
enum Search {
    @available(iOS 27.0, *)
    @AppEnum(schema: .clock.stopwatchState)
    enum State: String {
        case paused, running
        static let persistentIdentifier = "SearchState"
        static let caseDisplayRepresentations: [State: DisplayRepresentation] = [
            .paused: "Paused", .running: "Running",
        ]
    }

    @available(iOS 27.0, *)
    @AppIntent(schema: .maps.shareETA)
    struct Share {
        static let persistentIdentifier = "ShareInSearch"
        var person: IntentPerson
        func perform() async throws -> some IntentResult { .result() }
    }
}

enum Library {
    @available(iOS 27.0, *)
    @AppEnum(schema: .clock.stopwatchState)
    enum State: String {
        case paused, running
        static let persistentIdentifier = "LibraryState"
        static let caseDisplayRepresentations: [State: DisplayRepresentation] = [
            .paused: "Paused", .running: "Running",
        ]
    }

    @available(iOS 27.0, *)
    @AppIntent(schema: .maps.shareETA)
    struct Share {
        static let persistentIdentifier = "ShareInLibrary"
        var person: IntentPerson
        func perform() async throws -> some IntentResult { .result() }
    }
}

@available(iOS 27.0, *)
@AppEnum(schema: .clock.timerState)
enum TimerPhase: String {
    case paused
    static let persistentIdentifier = "PhaseOfTimer"
    static let caseDisplayRepresentations: [TimerPhase: DisplayRepresentation] = [.paused: "Paused"]
}

@available(iOS 27.0, *)
@AppIntent(schema: .maps.shareETA)
struct ShareOld: CustomIntentMigratedAppIntent {
    static let intentClassName = "OldShareIntent"
    var person: IntentPerson
    func perform() async throws -> some IntentResult { .result() }
}
