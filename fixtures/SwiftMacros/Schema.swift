// Types of the app that are one of Apple's schemas.
import AppIntents

public enum Album: String, AppEnum {
    case all
    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Album"
    public static let caseDisplayRepresentations: [Album: DisplayRepresentation] = [.all: "All"]
}

// MARK: - Intents

@AppIntent(schema: .photos.updateAsset)
struct Update {
    var target: String
    var name: String
    /// It is optional.
    var isFavorite: Bool?
    @Parameter var isHidden: Bool
    static var size = 5
    // Not a part of the schema.
    var other: String?
    func perform() async throws -> some IntentResult { .result() }
}

@AppIntent(schema: .photos.openAsset)
struct Open {
    var target: Album
    func perform() async throws -> some IntentResult { .result() }
}

@AppIntent(schema: .photos.deleteAlbum)
struct Delete: AppIntent {
    var entities: [Photos]
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@available(macOS, unavailable)
@AppIntent(schema: .audio.playAudio)
package struct Play {
    package init() {}
    package func perform() async throws -> some IntentResult { .result() }
}

enum Outer {
    @AppIntent(schema: .photos.openAlbum)
    fileprivate struct Inner: OpenIntent {
        @IntentParameter var target: Album
        func perform() async throws -> some IntentResult { .result() }
    }
}

@AppIntent(schema: .photos.search)
struct Search {
    static let searchScopes: [StringSearchScope] = [.general]
    var criteria: StringSearchCriteria
    func perform() async throws -> some IntentResult { .result() }
}

@AssistantIntent(schema: .photos.search)
struct OldSearch {
    static let searchScopes: [StringSearchScope] = [.general]
    var criteria: StringSearchCriteria
    func perform() async throws -> some IntentResult { .result() }
}

@AssistantIntent(schema: .photos.createAlbum)
public struct OldCreate: AppIntent {
    var name: String
    public init() {}
    public func perform() async throws -> some IntentResult { .result() }
}

// MARK: - Entities

struct Query<Entity: AppEntity>: EntityQuery where Entity.ID == String {
    func entities(for identifiers: [String]) async throws -> [Entity] { [] }
}

@AppEntity(schema: .photos.album)
struct Photos {
    static let defaultQuery = Query<Photos>()
    let id: String
    var name: String
    var albumType: Album { .all }
    var creationDate: Date? { get async { nil } }
    @Property(title: "Size") var size: Int
    var displayRepresentation: DisplayRepresentation { "Album" }
}

@available(iOS 27.0, *)
@AppEntity(schema: .journal.entry)
class Entry: AppEntity, @unchecked Sendable {
    static let defaultQuery = Query<Entry>()
    let id = "1"
    @Property var title: String?
    var message: String?
    @ComputedProperty var entryDate: Date? { nil }
    static var mediaItems: [String] { [] }
    var displayRepresentation: DisplayRepresentation { "Entry" }
}

@AssistantEntity(schema: .photos.album)
struct OldAlbum {
    static let defaultQuery = Query<OldAlbum>()
    let id: String
    var name: String
    @Property var albumType: Album
    var displayRepresentation: DisplayRepresentation { "Album" }
}

// MARK: - Enums

@AppEnum(schema: .photos.albumType)
enum Kind: String {
    case custom, favorites
    static let caseDisplayRepresentations: [Kind: DisplayRepresentation] = [
        .custom: "Custom", .favorites: "Favorites",
    ]
}

@AssistantEnum(schema: .photos.filterType)
public nonisolated enum OldKind: String, AppEnum {
    case noir
    public static let caseDisplayRepresentations: [OldKind: DisplayRepresentation] = [.noir: "Noir"]
}

// MARK: - With files

@AppIntent(schema: .messages.sendMessage)
struct Send {
    var attachments: [IntentFile]
    var audioMessage: IntentFile?
    var content: String?
    func perform() async throws -> some IntentResult { .result() }
}

@AssistantIntent(schema: .wordProcessor.addImageToPage)
struct OldImage {
    var image: IntentFile
    func perform() async throws -> some IntentResult { .result() }
}

// MARK: - With the type of the schema

@AppEnum(schema: AppSchema.Enum.photos.albumType)
enum TypedKind: String {
    case custom
    static let caseDisplayRepresentations: [TypedKind: DisplayRepresentation] = [.custom: "Own"]
}

@AssistantEnum(schema: AssistantSchemas.EnumSchema.photos.filterType)
enum OldTypedKind: String {
    case noir
    static let caseDisplayRepresentations: [OldTypedKind: DisplayRepresentation] = [.noir: "Noir"]
}

@AppIntent(schema: AppIntents.AppSchema.Intent.photos.openAsset)
struct TypedOpen {
    var target: Album
    func perform() async throws -> some IntentResult { .result() }
}

// The macros make nothing for these, without a message.

@AppIntent(schema: .photos.openAsset.self)
struct IntentItself { var target: String }

@AppEntity(schema: .photos.album.self)
struct EntityItself { var name: String }

@AppEnum(schema: .photos.albumType.self)
enum EnumItself: String { case custom }

@AssistantIntent(schema: .photos.`openAsset`)
struct OldTicks { var target: String }

@AssistantEntity(schema: .`photos`.album)
struct OldDomainTicks { var name: String }

@AssistantEnum(schema: .photos.albumType.self)
enum OldItself: String { case custom }

@AssistantEntity(schema: (.photos.album))
struct OldBrackets { var name: String }

@AssistantIntent(schema: AssistantSchemas.IntentSchema.photos.openAsset.self)
struct TypedItself { var target: String }

@AppEnum(schema: (.photos.albumType).self)
enum BracketsItself: String { case custom }
