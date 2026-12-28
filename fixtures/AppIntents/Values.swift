// The types of the system that iOS 18 has too.
import AppIntents
import CoreLocation
import UniformTypeIdentifiers

struct Send: AppIntent {
    static let title: LocalizedStringResource = "Send"
    @Parameter(title: "File") var file: IntentFile
    @Parameter(title: "Files") var files: [IntentFile]
    @Parameter(title: "Maybe") var maybe: IntentFile?
    @Parameter(title: "Image", supportedTypeIdentifiers: ["public.image", "public.image"]) var image: IntentFile
    @Parameter(title: "Nothing", default: [], supportedTypeIdentifiers: []) var nothing: [IntentFile]
    @Parameter(title: "Person") var person: IntentPerson
    @Parameter(title: "People") var people: [IntentPerson]
    @Parameter(title: "Price") var price: IntentCurrencyAmount
    @Parameter(title: "Euros", currencyCodes: ["EUR", "USD"], inclusiveRange: (1.5, 5)) var euros: IntentCurrencyAmount
    @Parameter(title: "Tip", default: IntentCurrencyAmount(amount: 2, currencyCode: "EUR")) var tip: IntentCurrencyAmount
    @Parameter(title: "Card") var card: IntentPaymentMethod
    func perform() async throws -> some IntentResult { .result() }
}

struct Meet: AppIntent {
    static let title: LocalizedStringResource = "Meet"
    @Parameter(title: "Day") var day: DateComponents
    @Parameter(title: "Date", kind: .date) var date: DateComponents
    @Parameter(title: "Time", kind: .time) var time: DateComponents?
    @Parameter(title: "Both") var both: [DateComponents]
    @Parameter(title: "Year", default: DateComponents(year: 2026), kind: .dateTime) var year: DateComponents
    @Parameter(title: "Address") var address: CLPlacemark
    @Parameter(title: "City", displayStyle: .city) var city: CLPlacemark
    @Parameter(title: "Name", displayStyle: .name) var name: CLPlacemark?
    @Parameter(title: "Street", displayStyle: .address) var street: [CLPlacemark]
    func perform() async throws -> some IntentResult { .result() }
}

struct Write: AppIntent {
    static let title: LocalizedStringResource = "Write"
    @Parameter(title: "Text") var text: AttributedString
    @Parameter(title: "Hello", default: "Hello") var hello: AttributedString
    @Parameter(title: "Texts") var texts: [AttributedString]?
    func perform() async throws -> some IntentResult { .result() }
}

enum Color: String, AppEnum {
    case red
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Color"
    static let caseDisplayRepresentations: [Color: DisplayRepresentation] = [.red: "Red"]
}

struct Note: AppEntity, Hashable {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Note"
    static let defaultQuery = Notes()
    let id: String
    var displayRepresentation: DisplayRepresentation { "Note" }
}

struct Notes: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Note] { [] }
}

struct Tag: AppIntent {
    static let title: LocalizedStringResource = "Tag"
    @Parameter(title: "Words", default: ["a"]) var words: Set<String>
    @Parameter(title: "Numbers", default: []) var numbers: Set<Int>?
    @Parameter(title: "Colors", default: [.red]) var colors: Set<Color>
    @Parameter(title: "Days", default: []) var days: Set<Date>
    @Parameter(title: "Notes") var notes: Set<Note>
    @Parameter(title: "Dates", kind: .date) var dates: Set<DateComponents>
    func perform() async throws -> some IntentResult { .result() }
}

func makeAddress() -> URL { URL(string: "https://example.com")! }
let address = makeAddress()

struct DefaultValues: AppIntent {
    static let title: LocalizedStringResource = "DefaultValues"
    @Parameter(title: "Link", default: URL(string: "https://example.com")!) var link: URL
    @Parameter(title: "Path", default: .init(filePath: "/a")) var path: URL?
    @Parameter(title: "Folder", default: .temporaryDirectory) var folder: URL
    @Parameter(title: "Made", default: makeAddress()) var made: URL
    @Parameter(title: "Known", default: address) var known: URL
    @Parameter(title: "None", default: []) var none: [URL]
    @Parameter(title: "One", default: [address, URL(string: "https://example.com/1")!, .temporaryDirectory]) var one: [URL]
    @Parameter(title: "Two", default: [URL(string: "https://example.com/1")!, URL(string: "https://example.com/2")!]) var two: [URL]
    @Parameter(title: "Long", default: URL(string: "https://example.com")!.appending(path: "a")) var long: URL
    @Parameter(title: "Encoded", default: [
        URL(string: "https://example.com/a b?100%#a#é")!, URL(string: "https://a:b:c@example.com:/%41 b")!,
        URL(string: "https://[::1]:80/%41")!, URL(string: "mailto:a:b/c:[d]")!, URL(fileURLWithPath: "/a b"),
        URL(string: "a b", encodingInvalidCharacters: false)!, URL(string: "https://exa mple.com")!,
        URL(string: "https://example.com:a")!, URL(string: "1:b")!,
    ]) var encoded: [URL]
    @Parameter(title: "Invalid", default: URL(string: "")!) var invalid: URL
    @Parameter(title: "Now", default: .now, kind: .time) var now: Date
    @Parameter(title: "Days", default: []) var days: [Date]
    @Parameter(title: "Nothing", default: nil) var nothing: Date?
    @Parameter(title: "Notes", default: [], size: 2) var notes: [Note]
    func perform() async throws -> some IntentResult { .result() }
}

struct Files: AppIntent {
    static let title: LocalizedStringResource = "Files"
    func perform() async throws -> some ReturnsValue<[IntentFile]?> { .result(value: []) }
}

struct Tags: AppIntent {
    static let title: LocalizedStringResource = "Tags"
    func perform() async throws -> some ReturnsValue<Set<String>> { .result(value: []) }
}
