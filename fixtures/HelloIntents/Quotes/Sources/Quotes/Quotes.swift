import AppIntents

/// The code of a package is in the app, and so is the description of its intents.
public struct QuotesPackage: AppIntentsPackage {}

public enum Topic: String, AppEnum {
    case work, rest

    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Topic"
    public static let caseDisplayRepresentations: [Topic: DisplayRepresentation] = [
        .work: "Work", .rest: "Rest",
    ]
}

public struct GetQuote: AppIntent {
    public static let title: LocalizedStringResource = "Get a Quote"

    @Parameter(title: "Topic", default: .rest) public var topic: Topic

    public static var parameterSummary: some ParameterSummary { Summary("Get a quote about \(\.$topic)") }

    public init() {}

    public func perform() async throws -> some IntentResult & ReturnsValue<String> & ProvidesDialog {
        let quote = topic == .work ? "Well begun is half done." : "Take it easy."
        return .result(value: quote, dialog: "\(quote)")
    }
}
