// What is not in the description yet, each with a warning.
import AppIntents
import CoreTransferable
import Foundation
import WidgetKit

struct Known: AppIntent {
    static let title: LocalizedStringResource = "Known"
    func perform() async throws -> some IntentResult { .result() }
}

struct Document: SyncableEntity, Equatable {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Document"
    static let defaultQuery = Documents()
    let id: String
    let text = ""
    var displayRepresentation: DisplayRepresentation { "Document" }
}

struct Documents: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Document] { [] }
}

struct Trip: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Trip"
    static let defaultQuery = Trips()
    let id: String
    @Property(title: "Name") var name: String
    @Property(title: "Document") var document: Document
    var displayRepresentation: DisplayRepresentation { "Trip" }
}

struct Trips: EntityPropertyQuery {
    static let properties = QueryProperties {
        Property(\Trip.$name) { EqualToComparator { $0 } }
        Property(\Trip.$document) { EqualToComparator { "\($0)" } }
    }
    static let sortingOptions = SortingOptions {
        SortableBy(\Trip.$name)
        SortableBy(\Trip.$document)
    }
    func entities(for identifiers: [String]) async throws -> [Trip] { [] }
    func entities(
        matching comparators: [String], mode: ComparatorMode, sortedBy: [Sort<Trip>], limit: Int?
    ) async throws -> [Trip] { [] }
}

struct WithEntity: AppIntent {
    static let title: LocalizedStringResource = "With an entity"
    @Parameter(title: "Document") var document: Document
    func perform() async throws -> some IntentResult { .result() }
}

struct WithSummary: AppIntent {
    static let title: LocalizedStringResource = "With a summary"
    @Parameter(title: "Text") var text: String
    static var parameterSummary: some ParameterSummary {
        When(widgetFamily: .oneOf, [.accessoryCorner]) {
            Summary("Small \(\.$text)")
        } otherwise: {
            Summary("Large \(\.$text)")
        }
    }
    func perform() async throws -> some IntentResult { .result() }
}

struct WithSize: AppIntent {
    static let title: LocalizedStringResource = "With a size"
    func perform() async throws -> some ReturnsValue<IntentWidgetFamily> {
        .result(value: .systemSmall)
    }
}

struct Generic<T: Sendable>: AppIntent {
    static var title: LocalizedStringResource { "Generic" }
    func perform() async throws -> some IntentResult { .result() }
}

struct Shared: AppEntity, Transferable {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Shared"
    static let defaultQuery = AllShared()
    static var transferRepresentation: some TransferRepresentation {
        ProxyRepresentation(exporting: \.id)
    }
    let id: String
    var displayRepresentation: DisplayRepresentation { "Shared" }
}

struct AllShared: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Shared] { [] }
}

struct SomeShared<T: Sendable>: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Shared] { [] }
}

struct SomeShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: Known(), phrases: ["Known in \(.applicationName)"], shortTitle: "Known", systemImageName: "a")
        AppShortcut(intent: WithSize(), phrases: ["Size in \(.applicationName)"], shortTitle: "Size", systemImageName: "b")
    }
}
