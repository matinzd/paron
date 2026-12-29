// Types that are one of Apple's schemas.
import AppIntents

// MARK: - With the macros of iOS 27

@AppEnum(schema: .photos.albumType)
enum AlbumType: String {
    case custom, favorites
    static let caseDisplayRepresentations: [AlbumType: DisplayRepresentation] = [
        .custom: "Mine", .favorites: "Favorites",
    ]
}

@AppEntity(schema: .photos.album)
struct Album: IndexedEntity {
    static let defaultQuery = Albums()
    let id: String
    @Property(title: "Heading") var name: String
    var creationDate: Date?
    var albumType: AlbumType
    // Not a part of the schema.
    @Property(title: "Stars") var stars: Int
    @Property var note: String?
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

struct Albums: EntityStringQuery {
    func entities(matching string: String) async throws -> [Album] { [] }
    func entities(for identifiers: [String]) async throws -> [Album] { [] }
}

@AppIntent(schema: .photos.createAlbum)
struct CreateAlbum {
    var name: String
    // Not a part of the schema.
    @Parameter(title: "Stars") var stars: Int?
    @Parameter var note: String?
    func perform() async throws -> some ReturnsValue<Album> { .result(value: album) }
    @Dependency private var album: Album
}

@AppIntent(schema: .photos.openAlbum)
struct OpenAlbum {
    static let title: LocalizedStringResource = "Open an Album"
    static let isAssistantOnly = true
    var target: Album
    func perform() async throws -> some IntentResult { .result() }
}

@AppIntent(schema: .photos.deleteAlbum)
struct DeleteAlbum {
    static let isDiscoverable = false
    static let isAssistantOnly = true
    var entities: [Album]
    func perform() async throws -> some IntentResult { .result() }
}

@AppIntent(schema: .photos.search)
struct SearchPhotos {
    static let searchScopes: [StringSearchScope] = [.general]
    var criteria: StringSearchCriteria
    func perform() async throws -> some IntentResult { .result() }
}

@AppEntity(schema: .browser.tab)
struct Tab {
    static let defaultQuery = Tabs()
    let id: String
    var name: String
    var url: URL?
    var isPrivate: Bool
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
}

struct Tabs: EntityStringQuery {
    func entities(matching string: String) async throws -> [Tab] { [] }
    func entities(for identifiers: [String]) async throws -> [Tab] { [] }
}

@AppIntent(schema: .browser.createTab)
struct CreateTab {
    // The schema has a default value.
    var isPrivate: Bool
    var url: URL?
    func perform() async throws -> some ReturnsValue<Tab> { .result(value: tab) }
    @Dependency private var tab: Tab
}

@available(iOS 27.0, *)
@AppEntity(schema: .audio.ambientSound)
struct Sound: IndexedEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Sound"
    static let defaultQuery = Sounds()
    let id: String
    @Property(indexingKey: \.title) var title: String
    @Property(title: "Note", indexingKey: \.comment) var note: String
    @ComputedProperty var length: Int { 1 }
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

@available(iOS 27.0, *)
struct Sounds: EntityStringQuery, EntityPropertyQuery {
    static let properties = QueryProperties {
        Property(\Sound.$note) { EqualToComparator { _ in 1 } }
    }
    static let sortingOptions = SortingOptions { SortableBy(\Sound.$title) }
    func entities(
        matching comparators: [Int], mode: ComparatorMode, sortedBy: [Sort<Sound>], limit: Int?
    ) async throws -> [Sound] { [] }
    func entities(matching string: String) async throws -> [Sound] { [] }
    func entities(for identifiers: [String]) async throws -> [Sound] { [] }
}

// MARK: - With the ones before it

// This is not its schema: @AssistantEnum(schema: .photos.assetType)
@available(iOS 18.0, *)
@AssistantEnum(
    schema: .photos.filterType
)
public enum Filter: String, AppEnum {
    case vivid, noir, silvertone, dramatic
    public static let isAssistantOnly = true
    public static let caseDisplayRepresentations: [Filter: DisplayRepresentation] = [
        .vivid: "Vivid", .noir: "Noir", .silvertone: "Silver", .dramatic: "Dramatic",
    ]
}

@AssistantEntity(schema: .photos.recognizedPerson) struct Person {
    static let isAssistantOnly = true
    static let defaultQuery = People()
    let id: String
    var name: String
    var isFavorite: Bool
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }
}

struct People: EntityStringQuery {
    func entities(matching string: String) async throws -> [Person] { [] }
    func entities(for identifiers: [String]) async throws -> [Person] { [] }
}

enum Old {
    @AssistantIntent(schema: .photos.updateRecognizedPerson)
    struct Update: AppIntent {
        var target: Person
        var name: String?
        var isFavorite: Bool?
        func perform() async throws -> some IntentResult { .result() }
    }
}

// MARK: - Without a schema, isAssistantOnly has no meaning

func isForSiri() -> Bool { true }

struct ForSiri: AppIntent {
    static let title: LocalizedStringResource = "For Siri"
    static let isAssistantOnly = true
    func perform() async throws -> some IntentResult { .result() }
}

struct PerhapsForSiri: AppIntent {
    static let title: LocalizedStringResource = "Perhaps for Siri"
    static let isAssistantOnly = isForSiri()
    func perform() async throws -> some IntentResult { .result() }
}

struct Pen: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Pen"
    static let defaultQuery = Pens()
    static let isAssistantOnly = isForSiri()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Pen" }
}

struct Pens: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Pen] { [] }
}

enum Color: String, AppEnum {
    case red
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Color"
    static let caseDisplayRepresentations: [Color: DisplayRepresentation] = [.red: "Red"]
    static let isAssistantOnly = isForSiri()
}
