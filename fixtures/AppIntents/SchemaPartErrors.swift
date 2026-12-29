import AppIntents
import CoreSpotlight
import UniformTypeIdentifiers

// Types that have the parts of their schemas, and break one of the other rules of Apple's tool.

// MARK: - Entities that Siri cannot find by a text

@available(iOS 27.0, *)
@AppEntity(schema: .presentation.document)
struct Presentation {
    static let defaultQuery = PresentationQuery()
    let id: String
    var name: String
    var displayRepresentation: DisplayRepresentation { "Presentation" }
}

@available(iOS 27.0, *)
struct PresentationQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Presentation] { [] }
}

@available(iOS 27.0, *)
@AppIntent(schema: .presentation.open)
struct OpenPresentation {
    var target: Presentation
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppEntity(schema: .spreadsheet.document)
struct Spreadsheet {
    static let defaultQuery = SpreadsheetQuery()
    let id: String
    var name: String
    var displayRepresentation: DisplayRepresentation { "Spreadsheet" }
}

@available(iOS 27.0, *)
struct SpreadsheetQuery: EntityStringQuery {
    func entities(matching string: String) async throws -> [Spreadsheet] { [] }
    func entities(for identifiers: [String]) async throws -> [Spreadsheet] { [] }
}

@available(iOS 27.0, *)
@AppIntent(schema: .spreadsheet.open)
struct OpenSpreadsheet {
    var target: Spreadsheet
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppEntity(schema: .wordProcessor.document)
struct Letter: IndexedEntity {
    static let defaultQuery = LetterQuery()
    let id: String
    var name: String
    var creationDate: Date?
    var modificationDate: Date?
    var displayRepresentation: DisplayRepresentation { "Letter" }
}

@available(iOS 27.0, *)
struct LetterQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Letter] { [] }
}

@available(iOS 27.0, *)
@AppIntent(schema: .wordProcessor.open)
struct OpenLetter {
    var target: Letter
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppEntity(schema: .browser.bookmark)
struct Bookmark {
    static let defaultQuery = BookmarkQuery()
    let id: String
    var name: String
    var url: URL
    var displayRepresentation: DisplayRepresentation { "Bookmark" }
}

@available(iOS 27.0, *)
struct BookmarkQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Bookmark] { [] }
}

@available(iOS 27.0, *)
struct BookmarkOfText: IntentValueQuery {
    func values(for input: String) async throws -> [Bookmark] { [] }
}

@available(iOS 27.0, *)
@AppIntent(schema: .browser.deleteBookmarks)
struct DeleteBookmarks {
    var entities: [Bookmark]
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppEntity(schema: .books.book)
struct Book {
    static let defaultQuery = BookQuery()
    let id: String
    var title: String?
    var seriesTitle: String?
    var author: String?
    var genre: String?
    var purchaseDate: Date?
    var url: URL?
    var displayRepresentation: DisplayRepresentation { "Book" }
}

@available(iOS 27.0, *)
struct BookQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Book] { [] }
}

@available(iOS 27.0, *)
struct PerhapsBooks: IntentValueQuery {
    func values(for input: String) async throws -> [Book?] { [] }
}

@available(iOS 27.0, *)
@AppIntent(schema: .books.openBook)
struct OpenBook {
    var target: Book
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppEntity(schema: .browser.tab)
struct Tab {
    static let defaultQuery = TabQuery()
    let id: String
    var name: String
    var isPrivate: Bool
    var url: URL?
    var displayRepresentation: DisplayRepresentation { "Tab" }
}

@available(iOS 27.0, *)
struct TabQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Tab] { [] }
}

@available(iOS 27.0, *)
@UnionValue enum TabOrText {
    case tab(Tab)
    case text(String)
}

// This does not count, because it can also find a text.
@available(iOS 27.0, *)
struct TabOfText: IntentValueQuery {
    func values(for input: String) async throws -> [TabOrText] { [] }
}

// The parameter that is not in the schema does not count.
@available(iOS 27.0, *)
@AppIntent(schema: .browser.closeTabs)
struct CloseTabs {
    var target: [Tab]
    var other: Tab?
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppEntity(schema: .audio.artist)
struct Artist {
    static let defaultQuery = ArtistQuery()
    let id: String
    var name: String
    var displayRepresentation: DisplayRepresentation { "Artist" }
}

@available(iOS 27.0, *)
struct ArtistQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Artist] { [] }
}

@available(iOS 27.0, *)
@AppEntity(schema: .audio.radioShow)
struct Show {
    static let defaultQuery = ShowQuery()
    let id: String
    var title: String
    var displayRepresentation: DisplayRepresentation { "Show" }
}

@available(iOS 27.0, *)
struct ShowQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Show] { [] }
}

@available(iOS 27.0, *)
@UnionValue enum Audio {
    case artist(Artist)
    case show(Show)
}

@available(iOS 27.0, *)
@AppEntity(schema: .maps.currentLocation)
struct Here {
    static let defaultQuery = HereQuery()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Here" }
}

@available(iOS 27.0, *)
struct HereQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Here] { [] }
}

@available(iOS 27.0, *)
@UnionValue enum MapPoint {
    case here(Here)
}

@available(iOS 27.0, *)
@AppIntent(schema: .maps.updateNavigationWaypoints)
struct UpdateWaypoints {
    var waypoints: [MapPoint]
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppIntent(schema: .audio.addToLibrary)
struct AddToLibrary {
    var audioEntity: Audio
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppIntent(schema: .audio.recognizeAudio)
struct Recognize {
    func perform() async throws -> some ReturnsValue<[OwnAudio]> { .result(value: []) }
}

@available(iOS 27.0, *)
@UnionValue enum OwnAudio {
    case artist(Artist)
    case name(String)
}

// MARK: - Keys for Spotlight

@available(iOS 27.0, *)
@AppEntity(schema: .notes.folder)
struct Folder {
    static let defaultQuery = FolderQuery()
    let id: String
    @Property(indexingKey: \.title) var name: String
    var parentFolder: Folder?
    @Property(indexingKey: \.comment) var more: String?
    var account: Account?
    var displayRepresentation: DisplayRepresentation { "Folder" }
}

@available(iOS 27.0, *)
struct FolderQuery: EntityStringQuery {
    func entities(matching string: String) async throws -> [Folder] { [] }
    func entities(for identifiers: [String]) async throws -> [Folder] { [] }
}

@available(iOS 27.0, *)
@AppEntity(schema: .notes.account)
struct Account {
    static let defaultQuery = AccountQuery()
    let id: String
    @Property(customIndexingKey: CSCustomAttributeKey(keyName: "account")!) var name: String
    var displayRepresentation: DisplayRepresentation { "Account" }
}

@available(iOS 27.0, *)
struct AccountQuery: EntityStringQuery {
    func entities(matching string: String) async throws -> [Account] { [] }
    func entities(for identifiers: [String]) async throws -> [Account] { [] }
}

@available(iOS 27.0, *)
@AppEntity(schema: .calendar.calendar)
struct Calendar {
    static let defaultQuery = CalendarQuery()
    let id: String
    @ComputedProperty(indexingKey: \.displayName) var title: String { "" }
    var displayRepresentation: DisplayRepresentation { "Calendar" }
}

@available(iOS 27.0, *)
struct CalendarQuery: EntityStringQuery {
    func entities(matching string: String) async throws -> [Calendar] { [] }
    func entities(for identifiers: [String]) async throws -> [Calendar] { [] }
}

@available(iOS 27.0, *)
@AppEntity(schema: .audio.playlist)
struct Playlist {
    static let defaultQuery = PlaylistQuery()
    let id: String
    @DeferredProperty var title: Int { get async throws { 1 } }
    @ComputedProperty var owner: String { "" }
    var createdByMe: Bool?
    var curatedForMe: Bool?
    var displayRepresentation: DisplayRepresentation { "Playlist" }
}

@available(iOS 27.0, *)
struct PlaylistQuery: EntityStringQuery {
    func entities(matching string: String) async throws -> [Playlist] { [] }
    func entities(for identifiers: [String]) async throws -> [Playlist] { [] }
}

// MARK: - Protocols

@available(iOS 18.0, *)
@AppEnum(schema: .photos.albumType)
enum AlbumType: String {
    case custom
    static let caseDisplayRepresentations: [AlbumType: DisplayRepresentation] = [.custom: "Mine"]
}

@available(iOS 18.0, *)
@AppEntity(schema: .photos.album)
struct Album {
    static let defaultQuery = AlbumQuery()
    let id: String
    var name: String
    var creationDate: Date?
    var albumType: AlbumType
    var displayRepresentation: DisplayRepresentation { "Album" }
}

@available(iOS 18.0, *)
struct AlbumQuery: EntityStringQuery {
    func entities(matching string: String) async throws -> [Album] { [] }
    func entities(for identifiers: [String]) async throws -> [Album] { [] }
}

@available(iOS 18.0, *)
@AssistantIntent(schema: .photos.openAlbum)
struct OpenAlbum {
    var target: Album
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18.0, *)
@AssistantIntent(schema: .photos.deleteAlbum)
struct DeleteAlbum {
    var entities: [Album]
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18.0, *)
@AssistantIntent(schema: .journal.createAudioEntry)
struct CreateAudioEntry {
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 18.0, *)
@AssistantEntity(schema: .files.file)
struct File {
    static let defaultQuery = FileQuery()
    let id: String
    var creationDate: Date?
    var fileModificationDate: Date?
    var displayRepresentation: DisplayRepresentation { "File" }
}

@available(iOS 18.0, *)
struct FileQuery: EntityStringQuery {
    func entities(matching string: String) async throws -> [File] { [] }
    func entities(for identifiers: [String]) async throws -> [File] { [] }
}

// MARK: - Kinds of files

@available(iOS 27.0, *)
@AppEntity(schema: .wordProcessor.page)
struct Page {
    static let defaultQuery = PageQuery()
    let id: String
    var document: Letter
    var pageIndex: Int
    var displayRepresentation: DisplayRepresentation { "Page" }
}

@available(iOS 27.0, *)
struct PageQuery: EntityStringQuery {
    func entities(matching string: String) async throws -> [Page] { [] }
    func entities(for identifiers: [String]) async throws -> [Page] { [] }
}

@available(iOS 27.0, *)
@AppIntent(schema: .wordProcessor.addImageToPage)
struct AddImage {
    @Parameter(supportedContentTypes: [.pdf, .movie]) var image: IntentFile
    var target: Page
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppIntent(schema: .notes.createNote)
struct CreateNote {
    @Parameter(supportedContentTypes: [.content]) var attachments: [IntentFile]
    var name: AttributedString
    var content: AttributedString?
    var folder: Folder?
    var isPinned: Bool
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppIntent(schema: .messages.draftMessage)
struct Draft {
    @Parameter(supportedContentTypes: []) var attachments: [IntentFile]
    var audioMessage: IntentFile?
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppIntent(schema: .wordProcessor.addVideoToPage)
struct AddVideo {
    @Parameter(supportedContentTypes: [.plainText, .mpeg4Movie]) var video: IntentFile
    var target: Page
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppIntent(schema: .wordProcessor.addAudioToPage)
struct AddAudio {
    @Parameter(title: "File", supportedTypeIdentifiers: ["public.jpeg"]) var audio: IntentFile
    var target: Page
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppEntity(schema: .spreadsheet.sheet)
struct Sheet {
    static let defaultQuery = SheetQuery()
    let id: String
    var name: String
    var spreadsheet: Spreadsheet
    var sheetIndex: Int
    var displayRepresentation: DisplayRepresentation { "Sheet" }
}

@available(iOS 27.0, *)
struct SheetQuery: EntityStringQuery {
    func entities(matching string: String) async throws -> [Sheet] { [] }
    func entities(for identifiers: [String]) async throws -> [Sheet] { [] }
}

@available(iOS 27.0, *)
@AppIntent(schema: .spreadsheet.addImageToSheet)
struct AddImageToSheet {
    @Parameter(title: "Image") var image: IntentFile
    var target: Sheet
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppIntent(schema: .spreadsheet.addVideoToSheet)
struct AddVideoToSheet {
    @Parameter(title: "File", supportedTypeIdentifiers: ["public.mpeg-4"]) var video: IntentFile
    var target: Sheet
    func perform() async throws -> some IntentResult { .result() }
}

@available(iOS 27.0, *)
@AppIntent(schema: .spreadsheet.addAudioToSheet)
struct AddAudioToSheet {
    @Parameter(supportedContentTypes: [.quickTimeMovie]) var audio: IntentFile
    var target: Sheet
    func perform() async throws -> some IntentResult { .result() }
}

// MARK: - The way an intent runs

@available(iOS 27.0, *)
@AppIntent(schema: .assistant.activate)
struct Activate {
    static let supportedModes: IntentModes = [.background, .foreground]
    func perform() async throws -> some IntentResult { .result() }
}

// MARK: - Cases without a name

@available(iOS 18.0, *)
@AppEnum(schema: .photos.filterType)
enum Filter: String {
    case warm, cold
    static let caseDisplayRepresentations: [Filter: DisplayRepresentation] = [.warm: "Warm"]
}

// The raw values count. The other cases are not looked at when one is missing.
@available(iOS 27.0, *)
@AppEnum(schema: .calendar.eventSpan)
enum Span: String {
    case this, all = "everything", later = "future", other
    static let caseDisplayRepresentations: [Span: DisplayRepresentation] = [.this: "This"]
}

@available(iOS 27.0, *)
@AppEnum(schema: .clock.timerState)
enum TimerState: String {
    case firing, paused, undefined, runs = "running", stopped
    static let caseDisplayRepresentations: [TimerState: DisplayRepresentation] = [:]
}
