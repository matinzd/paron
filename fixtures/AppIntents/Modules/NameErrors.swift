import AppIntents

// The library has the same names.

enum Kind: String, AppEnum {
    case small
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Kind"
    static let caseDisplayRepresentations: [Kind: DisplayRepresentation] = [.small: "Small"]
}

struct FindFilm: AppIntent {
    static let title: LocalizedStringResource = "Find a Film"
    func perform() async throws -> some IntentResult { .result() }
}

struct One: AppIntentsPackage {}
struct Two: AppIntentsPackage {}
