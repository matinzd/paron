// The queries that find something from a value.
import AppIntents
import CoreLocation
import GeoToolbox
import LinkPresentation

struct Song: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Song"
    static let defaultQuery = Songs()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Song" }
}

struct Songs: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Song] { [] }
}

enum Mood: String, AppEnum {
    case happy, sad
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Mood"
    static let caseDisplayRepresentations: [Mood: DisplayRepresentation] = [
        .happy: "Happy", .sad: "Sad",
    ]
}

@UnionValue enum Found {
    case song(Song)
    case text(String)
}

struct SongsFromText: IntentValueQuery {
    func values(for input: String) async throws -> [Song] { [] }
}

struct SongsFromPerson: IntentValueQuery {
    func values(for input: IntentPerson) async throws -> [Song] { [] }
}

struct SongsFromPlace: IntentValueQuery {
    func values(for input: CLPlacemark) async throws -> [Song] { [] }
}

struct SongsFromSong: IntentValueQuery {
    func values(for input: Song) async throws -> [Song] { [] }
}

struct SongsFromMood: IntentValueQuery {
    func values(for input: Mood) async throws -> [Song] { [] }
}

struct SongsFromTexts: IntentValueQuery {
    func values(for input: [String]) async throws -> [Song] { [] }
}

struct SongsFromOptional: IntentValueQuery {
    func values(for input: Int?) async throws -> [Song] { [] }
}

struct SongsFromUnion: IntentValueQuery {
    func values(for input: Found) async throws -> [Song] { [] }
}

struct UnionFromDate: IntentValueQuery {
    func values(for input: Date) async throws -> [Found] { [] }
}

struct TextFromNumber: IntentValueQuery {
    func values(for input: Double) async throws -> [String] { [] }
}

struct MoodFromFile: IntentValueQuery {
    func values(for input: IntentFile) async throws -> [Mood] { [] }
}

struct TextFromLink: IntentValueQuery {
    func values(for input: URL) async throws -> [String] { [] }
}

@available(iOS 27.0, *)
struct Newer: IntentValueQuery {
    func values(for input: Bool) async throws -> [Song] { [] }
}

/// It is also a query for the identifiers.
struct Both: EntityStringQuery, IntentValueQuery {
    static let findIntentDescription: IntentDescription? = "Finds songs."
    @Dependency var store: String
    func entities(for identifiers: [String]) async throws -> [Song] { [] }
    func entities(matching string: String) async throws -> [Song] { [] }
    func values(for input: String) async throws -> [Song] { [] }
}

struct PerhapsSongs: IntentValueQuery {
    func values(for input: String) async throws -> [Song?] { [] }
}

struct SongsInLists: IntentValueQuery {
    func values(for input: String) async throws -> [[Song]] { [] }
}

// MARK: - Entities whose default query takes a value

struct FromText: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Text"
    static let defaultQuery = FromTextQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Text" }
}

struct FromTextQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromText] { [] }
    func values(for input: String) async throws -> [FromText] { [] }
}

struct FromPerhapsText: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "PerhapsText"
    static let defaultQuery = FromPerhapsTextQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "PerhapsText" }
}

struct FromPerhapsTextQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromPerhapsText] { [] }
    func values(for input: String?) async throws -> [FromPerhapsText] { [] }
}

struct FromTexts: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Texts"
    static let defaultQuery = FromTextsQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Texts" }
}

struct FromTextsQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromTexts] { [] }
    func values(for input: [String]) async throws -> [FromTexts] { [] }
}

struct FromStyledText: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "StyledText"
    static let defaultQuery = FromStyledTextQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "StyledText" }
}

struct FromStyledTextQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromStyledText] { [] }
    func values(for input: AttributedString) async throws -> [FromStyledText] { [] }
}

struct FromLink: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Link"
    static let defaultQuery = FromLinkQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Link" }
}

struct FromLinkQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromLink] { [] }
    func values(for input: URL) async throws -> [FromLink] { [] }
}

struct FromNumber: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Number"
    static let defaultQuery = FromNumberQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Number" }
}

struct FromNumberQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromNumber] { [] }
    func values(for input: Int) async throws -> [FromNumber] { [] }
}

struct FromPerson: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Person"
    static let defaultQuery = FromPersonQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Person" }
}

struct FromPersonQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromPerson] { [] }
    func values(for input: IntentPerson) async throws -> [FromPerson] { [] }
}

struct FromPersons: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Persons"
    static let defaultQuery = FromPersonsQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Persons" }
}

struct FromPersonsQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromPersons] { [] }
    func values(for input: [IntentPerson]) async throws -> [FromPersons] { [] }
}

struct FromFile: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "File"
    static let defaultQuery = FromFileQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "File" }
}

struct FromFileQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromFile] { [] }
    func values(for input: IntentFile) async throws -> [FromFile] { [] }
}

struct FromPlacemark: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Placemark"
    static let defaultQuery = FromPlacemarkQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Placemark" }
}

struct FromPlacemarkQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromPlacemark] { [] }
    func values(for input: CLPlacemark) async throws -> [FromPlacemark] { [] }
}

struct FromPlace: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Place"
    static let defaultQuery = FromPlaceQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Place" }
}

struct FromPlaceQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromPlace] { [] }
    func values(for input: PlaceDescriptor) async throws -> [FromPlace] { [] }
}

struct FromWebsite: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Website"
    static let defaultQuery = FromWebsiteQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Website" }
}

struct FromWebsiteQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromWebsite] { [] }
    func values(for input: LinkMetadata) async throws -> [FromWebsite] { [] }
}

struct FromPersonName: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "PersonName"
    static let defaultQuery = FromPersonNameQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "PersonName" }
}

struct FromPersonNameQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromPersonName] { [] }
    func values(for input: PersonNameComponents) async throws -> [FromPersonName] { [] }
}

struct FromDuration: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Duration"
    static let defaultQuery = FromDurationQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Duration" }
}

struct FromDurationQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromDuration] { [] }
    func values(for input: Duration) async throws -> [FromDuration] { [] }
}

struct FromLength: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Length"
    static let defaultQuery = FromLengthQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Length" }
}

struct FromLengthQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromLength] { [] }
    func values(for input: Measurement<UnitLength>) async throws -> [FromLength] { [] }
}

struct FromMoney: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Money"
    static let defaultQuery = FromMoneyQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Money" }
}

struct FromMoneyQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromMoney] { [] }
    func values(for input: IntentCurrencyAmount) async throws -> [FromMoney] { [] }
}

struct FromPayment: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Payment"
    static let defaultQuery = FromPaymentQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Payment" }
}

struct FromPaymentQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromPayment] { [] }
    func values(for input: IntentPaymentMethod) async throws -> [FromPayment] { [] }
}

struct FromSong: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Song"
    static let defaultQuery = FromSongQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Song" }
}

struct FromSongQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromSong] { [] }
    func values(for input: Song) async throws -> [FromSong] { [] }
}

struct FromUnion: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Union"
    static let defaultQuery = FromUnionQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Union" }
}

struct FromUnionQuery: EntityQuery, IntentValueQuery {
    func entities(for identifiers: [String]) async throws -> [FromUnion] { [] }
    func values(for input: Found) async throws -> [FromUnion] { [] }
}

struct Page: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Page"
    static let defaultQuery = Pages()
    let id: String
    @Property(title: "Text") var text: String
    var displayRepresentation: DisplayRepresentation { "Page" }
}

/// The description does not have the properties to search by.
struct Pages: EntityPropertyQuery, IntentValueQuery {
    static let properties = QueryProperties { Property(\Page.$text) { EqualToComparator { $0 } } }
    static let sortingOptions = SortingOptions { SortableBy(\Page.$text) }
    func entities(for identifiers: [String]) async throws -> [Page] { [] }
    func entities(
        matching comparators: [String], mode: ComparatorMode, sortedBy: [Sort<Page>], limit: Int?
    ) async throws -> [Page] { [] }
    func values(for input: String) async throws -> [Page] { [] }
}
