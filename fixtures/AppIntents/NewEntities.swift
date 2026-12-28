// Kinds of entities and properties that need a newer iOS.
import AppIntents
import CoreSpotlight

struct Settings: UniqueAppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Settings"
    static let defaultQuery = OnlySettings()
    var displayRepresentation: DisplayRepresentation { "Settings" }
}

struct OnlySettings: UniqueAppEntityQuery {
    func uniqueEntity() async throws -> Settings { Settings() }
}

struct Profile: UniqueAppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Profile"
    static let defaultQuery = UniqueAppEntityProvider<Profile>()
    var displayRepresentation: DisplayRepresentation { "Profile" }
}

struct Page: IndexedEntity, URLRepresentableEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Page"
    static let defaultQuery = Pages()
    static var urlRepresentation: URLRepresentation { "https://example.com/\(.id)" }
    let id: String
    @Property var firstLine: String
    @Property(title: "Title", indexingKey: \.title) var title: String
    @Property(title: "Kind", customIndexingKey: CSCustomAttributeKey(keyName: "kind")!) var kind: String
    @ComputedProperty(title: "Long") var isLong: Bool { false }
    @ComputedProperty(indexingKey: \.displayName) var shortName: String { "" }
    @DeferredProperty(title: "Views") var views: Int { get async throws { 0 } }
    var displayRepresentation: DisplayRepresentation { "Page" }
}

struct Pages: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Page] { [] }
}

struct Words: DynamicOptionsProvider {
    func results() async throws -> [String] { [] }
}

struct ShowsPage: AppIntent {
    static let title: LocalizedStringResource = "Shows a page"
    @Parameter var page: Page
    @Parameter(title: "Word", default: "a", optionsProvider: Words()) var word: String
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
struct Newer: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Newer"
    static let defaultQuery = NewerOnes()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Newer" }
}

@available(iOS 27.0, *)
struct NewerOnes: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Newer] { [] }
}

struct ShowsProfile: AppIntent {
    static let title: LocalizedStringResource = "Shows the profile"
    @Parameter(title: "Profile") var profile: Profile
    func perform() async throws -> some IntentResult { .result() }
}
