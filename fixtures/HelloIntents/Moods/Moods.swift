import AppIntents

/// The intents of a framework, which has its own description of them.
public struct MoodsPackage: AppIntentsPackage {}

public struct Mood: AppEntity {
    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Mood"
    public static let defaultQuery = Moods()

    public let id: String

    public var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }

    static let all = ["Calm", "Happy", "Tired"].map(Mood.init)
}

public struct Moods: EntityQuery {
    public init() {}

    public func entities(for identifiers: [String]) async throws -> [Mood] {
        Mood.all.filter { identifiers.contains($0.id) }
    }

    public func suggestedEntities() async throws -> [Mood] { Mood.all }
}

public struct SetMood: AppIntent {
    public static let title: LocalizedStringResource = "Set the Mood"

    @Parameter(title: "Mood") public var mood: Mood

    public static var parameterSummary: some ParameterSummary { Summary("Set the mood to \(\.$mood)") }

    public init() {}

    public func perform() async throws -> some IntentResult & ReturnsValue<Mood> {
        UserDefaults.standard.set(mood.id, forKey: "mood")
        return .result(value: mood)
    }
}
