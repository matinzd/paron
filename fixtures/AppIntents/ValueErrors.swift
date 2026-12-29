import AppIntents
import UniformTypeIdentifiers

extension UTType { static let note = UTType(exportedAs: "com.example.note") }
let pdf = UTType.pdf
enum Types { static let pdf = UTType.pdf }
let name = "a"
let count: Int = 5
let types: [UTType] = [.pdf]
func makeAddress() -> URL { URL(string: "https://example.com")! }

extension Duration { static func hours(_ number: Int) -> Duration { .seconds(number * 3600) } }

struct IntentA: AppIntent {
    static let title: LocalizedStringResource = "IntentA"
    @Parameter(title: "Value", supportedContentTypes: [.note]) var value: IntentFile
    func perform() async throws -> some IntentResult { .result() }
}

struct IntentB: AppIntent {
    static let title: LocalizedStringResource = "IntentB"
    @Parameter(title: "Value", supportedContentTypes: [.jpegxl]) var value: IntentFile
    func perform() async throws -> some IntentResult { .result() }
}

struct IntentC: AppIntent {
    static let title: LocalizedStringResource = "IntentC"
    @Parameter(title: "Value", supportedContentTypes: [pdf]) var value: IntentFile
    func perform() async throws -> some IntentResult { .result() }
}

struct IntentD: AppIntent {
    static let title: LocalizedStringResource = "IntentD"
    @Parameter(title: "Value", supportedContentTypes: [.pdf, UTType(name)!]) var value: IntentFile
    func perform() async throws -> some IntentResult { .result() }
}

struct IntentE: AppIntent {
    static let title: LocalizedStringResource = "IntentE"
    @Parameter(title: "Value", default: URL(string: name)!) var value: URL
    func perform() async throws -> some IntentResult { .result() }
}

struct IntentF: AppIntent {
    static let title: LocalizedStringResource = "IntentF"
    @Parameter(title: "Value", default: [makeAddress()]) var value: [URL]
    func perform() async throws -> some IntentResult { .result() }
}

struct IntentG: AppIntent {
    static let title: LocalizedStringResource = "IntentG"
    @Parameter(title: "Value", default: .seconds(count)) var value: Duration
    func perform() async throws -> some IntentResult { .result() }
}

struct IntentH: AppIntent {
    static let title: LocalizedStringResource = "IntentH"
    @Parameter(title: "Value", default: .hours(count)) var value: Duration
    func perform() async throws -> some IntentResult { .result() }
}

struct IntentI: AppIntent {
    static let title: LocalizedStringResource = "IntentI"
    @Parameter(title: "Value", default: Duration(secondsComponent: Int64(count), attosecondsComponent: 0)) var value: Duration
    func perform() async throws -> some IntentResult { .result() }
}

struct FileA: FileEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "FileA"
    static let supportedContentTypes: [UTType] = types
    static let defaultQuery = FileAs()
    let id: FileEntityIdentifier
    var displayRepresentation: DisplayRepresentation { "FileA" }
}

struct FileAs: EntityQuery {
    func entities(for identifiers: [FileEntityIdentifier]) async throws -> [FileA] { [] }
}

struct FileB: FileEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "FileB"
    static let supportedContentTypes: [UTType] = [.pdf, pdf]
    static let defaultQuery = FileBs()
    let id: FileEntityIdentifier
    var displayRepresentation: DisplayRepresentation { "FileB" }
}

struct FileBs: EntityQuery {
    func entities(for identifiers: [FileEntityIdentifier]) async throws -> [FileB] { [] }
}

struct IntentJ: AppIntent {
    static let title: LocalizedStringResource = "IntentJ"
    @Parameter(title: "Value", supportedContentTypes: [Types.pdf]) var value: IntentFile
    func perform() async throws -> some IntentResult { .result() }
}

struct Nested: AppIntent {
    static let title: LocalizedStringResource = "Nested"
    func perform() async throws -> some ReturnsValue<Set<[String]>> { .result(value: []) }
}

struct IntentK: AppIntent {
    static let title: LocalizedStringResource = "IntentK"
    @Parameter(title: "Value", default: [Measurement(value: 1, unit: .meters)])
    var value: [Measurement<UnitLength>]
    func perform() async throws -> some IntentResult { .result() }
}

struct IntentL: AppIntent {
    static let title: LocalizedStringResource = "IntentL"
    @Parameter(title: "Value", default: Set([])) var value: Set<Measurement<UnitLength>>
    func perform() async throws -> some IntentResult { .result() }
}
