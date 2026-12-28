// The properties of an entity that have a getter of their own.
import AppIntents
import CoreSpotlight

struct Film: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Film"
    static let defaultQuery = Films()

    let id: String
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }

    @ComputedProperty var plain: String { id }
    @ComputedProperty(title: "Year") public var year: Int { get { 2026 } }
    @ComputedProperty(indexingKey: \.title) var indexed: String? { id }
    @ComputedProperty(title: "Notes", indexingKey: \.contentDescription) var notes: String? {
        get { id }
        nonmutating set { print(newValue ?? "") }
    }
    @ComputedProperty(customIndexingKey: CSCustomAttributeKey(keyName: "studio")!)
    var studio: String { id }
    @ComputedProperty(title: LocalizedStringResource("Cast", comment: "The actors"))
    var cast: [String] { [id] }
    @ComputedProperty var spaced  :  Optional<String> { id }

    @DeferredProperty var later: String { get async throws { id } }
    @DeferredProperty(title: "Rating") private var rating: Int { get async { 5 } }
    @DeferredProperty(title: "Plot", indexingKey: \.title) var plot: String {
        get async throws { id }
    }
}

struct Films: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Film] { [] }
}

/// The name of an inner type has no outer one.
enum Outer {
    struct Inner: AppEntity {
        static let typeDisplayRepresentation: TypeDisplayRepresentation = "Inner"
        static let defaultQuery = Inners()

        let id: String
        var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }

        @ComputedProperty var name: String { id }
        @DeferredProperty var size: Int { get async { 1 } }
    }

    struct Inners: EntityQuery {
        func entities(for identifiers: [String]) async throws -> [Inner] { [] }
    }
}

/// A class has constants.
final class Studio: AppEntity, Sendable {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Studio"
    static let defaultQuery = Studios()

    let id = ""
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(id)") }

    @ComputedProperty(title: "Name") public var name: String { id }
}

struct Studios: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Studio] { [] }
}
