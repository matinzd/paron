import AppIntents

extension Tag {
    static var defaultQuery: Tags { Tags() }
}

struct Tags: EntityStringQuery {
    func entities(for identifiers: [String]) async throws -> [Tag] { [] }
    func entities(matching string: String) async throws -> [Tag] { [] }
}

extension Places: EntityStringQuery {
    func entities(matching string: String) async throws -> [Place] { [] }
}

extension Tone {
    static let caseDisplayRepresentations: [Tone: DisplayRepresentation] = [
        .plain: "Plain", .loud: "Loud",
    ]
}

extension AddTag {
    static let description = IntentDescription("The text is in another file.")
    static let isDiscoverable = false
}

@available(iOS 18.0, *)
extension NewIntent {
    static let openAppWhenRun = true
}

extension Late: AppIntent {
    static let title: LocalizedStringResource = "Late"
}
