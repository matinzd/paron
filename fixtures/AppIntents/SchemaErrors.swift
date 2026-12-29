import AppIntents

let shown: TypeDisplayRepresentation = "Name"

@AppEntity(schema: .photos.recognizedPerson)
struct Person {
    static let defaultQuery = People()
    let id: String
    var name: String
    var isFavorite: Bool
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

// Before iOS 18, the property has no title.
struct People: EntityStringQuery, EntityPropertyQuery {
    static let properties = QueryProperties {
        Property(\Person.$isFavorite) { EqualToComparator { _ in 1 } }
    }
    static let sortingOptions = SortingOptions { SortableBy(\Person.$isFavorite) }
    func entities(
        matching comparators: [Int], mode: ComparatorMode, sortedBy: [Sort<Person>], limit: Int?
    ) async throws -> [Person] { [] }
    func entities(matching string: String) async throws -> [Person] { [] }
    func entities(for identifiers: [String]) async throws -> [Person] { [] }
}

@AppEntity(schema: .photos.album)
struct Album {
    static let defaultQuery = Albums()
    let id: String
    var name: String
    var creationDate: Date?
    var albumType: AlbumType
    // Not a part of the schema.
    @Property var note: String
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

struct Albums: EntityStringQuery, EntityPropertyQuery {
    static let properties = QueryProperties {
        Property(\Album.$note) { EqualToComparator { _ in 1 } }
    }
    static let sortingOptions = SortingOptions { SortableBy(\Album.$note) }
    func entities(
        matching comparators: [Int], mode: ComparatorMode, sortedBy: [Sort<Album>], limit: Int?
    ) async throws -> [Album] { [] }
    func entities(matching string: String) async throws -> [Album] { [] }
    func entities(for identifiers: [String]) async throws -> [Album] { [] }
}

@AppEnum(schema: .photos.albumType)
enum AlbumType: String {
    case custom, favorites
    static var typeDisplayRepresentation: TypeDisplayRepresentation { shown }
    static let caseDisplayRepresentations: [AlbumType: DisplayRepresentation] = [
        .custom: "Mine", .favorites: "Favorites",
    ]
}

@available(iOS 27.0, *)
@AppEntity(schema: .notes.account)
struct Account {
    static let defaultQuery = Accounts()
    static var typeDisplayRepresentation: TypeDisplayRepresentation { shown }
    let id: String
    var name: String
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

@available(iOS 27.0, *)
struct Accounts: EntityStringQuery {
    func entities(matching string: String) async throws -> [Account] { [] }
    func entities(for identifiers: [String]) async throws -> [Account] { [] }
}
