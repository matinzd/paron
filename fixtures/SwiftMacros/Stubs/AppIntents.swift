// What the macros of App Intents need from it, and nothing more. The real one is in Apple's SDK,
// so a test cannot use it.
import CoreSpotlight
@_exported import Foundation

// MARK: - Types that a Foundation for Linux does not have

public struct LocalizedStringResource: ExpressibleByStringInterpolation, Sendable {
    public init(stringLiteral value: String) {}
    public init(_ key: String, comment: StaticString? = nil) {}
}

// MARK: - Values

public protocol _IntentValue {}
extension String: _IntentValue {}
extension Int: _IntentValue {}
extension Double: _IntentValue {}
extension Bool: _IntentValue {}
extension Date: _IntentValue {}
extension URL: _IntentValue {}
extension Array: _IntentValue where Element: _IntentValue {}
extension Optional: _IntentValue where Wrapped: _IntentValue {}

public struct DisplayRepresentation: ExpressibleByStringLiteral, Sendable {
    public init(title: LocalizedStringResource) {}
    public init(stringLiteral value: String) {}
}

public struct TypeDisplayRepresentation: ExpressibleByStringLiteral, Sendable {
    public init(stringLiteral value: String) {}
}

public protocol AppEnum: _IntentValue, RawRepresentable, Hashable {
    static var typeDisplayRepresentation: TypeDisplayRepresentation { get }
    static var caseDisplayRepresentations: [Self: DisplayRepresentation] { get }
}

// MARK: - Entities

public protocol EntityQuery {
    associatedtype Entity: AppEntity
    init()
    func entities(for identifiers: [String]) async throws -> [Entity]
}

public protocol AppEntity: _IntentValue, Identifiable where ID == String {
    associatedtype DefaultQuery: EntityQuery
    static var typeDisplayRepresentation: TypeDisplayRepresentation { get }
    static var defaultQuery: DefaultQuery { get }
    var displayRepresentation: DisplayRepresentation { get }
}

public struct EntityProperty<Value>: @unchecked Sendable {
    public typealias Attribute = PartialKeyPath<CSSearchableItemAttributeSet>

    public init<Entity: AppEntity>(
        identifier: String, title: LocalizedStringResource = "", indexingKey: Attribute? = nil,
        getter: KeyPath<Entity, Value>
    ) {}
    public init<Entity: AppEntity>(
        identifier: String, customIndexingKey: CSCustomAttributeKey,
        getter: KeyPath<Entity, Value>
    ) {}
    public init<Entity: AppEntity>(
        identifier: String, title: LocalizedStringResource = "", indexingKey: Attribute? = nil,
        getSetter: ReferenceWritableKeyPath<Entity, Value>
    ) {}
    public init<Entity: AppEntity>(
        identifier: String, title: LocalizedStringResource = "", indexingKey: Attribute? = nil,
        asyncGetter: @escaping (Entity) async throws -> Value
    ) {}
}

@attached(peer, names: prefixed(`$`), prefixed(_))
@attached(accessor, names: named(get), named(set))
public macro ComputedProperty(
    title: LocalizedStringResource = "",
    indexingKey: PartialKeyPath<CSSearchableItemAttributeSet>? = nil,
    customIndexingKey: CSCustomAttributeKey? = nil
) = #externalMacro(module: "AppIntentsMacros", type: "EntityPropertyMacro")

@attached(peer, names: prefixed(`$`), prefixed(_))
@attached(accessor, names: named(get), named(set))
public macro DeferredProperty(
    title: LocalizedStringResource = "",
    indexingKey: PartialKeyPath<CSSearchableItemAttributeSet>? = nil
) = #externalMacro(module: "AppIntentsMacros", type: "EntityPropertyMacro")

// MARK: - Union values

public struct IntentParameterContext<Value> {}

public protocol Resolver<Input, Output> {
    associatedtype Input
    associatedtype Output
    init()
    func resolve(from input: Input, context: IntentParameterContext<Output>) async throws -> Output?
}

public protocol ResolverSpecification {}
public struct Resolvers: ResolverSpecification {}

@resultBuilder
public enum ResolverSpecificationBuilder<Value> {
    public static func buildExpression<R: Resolver>(_ it: R) -> R where R.Output == Value { it }
    public static func buildBlock<each R: Resolver>(_ all: repeat each R) -> Resolvers {
        Resolvers()
    }
}

public protocol _IntentValueRepresentable: _IntentValue {
    associatedtype Specification: ResolverSpecification
    static var allIntentValueTypes: [any _IntentValue.Type] { get }
    var asIntentValue: any _IntentValue { get }
    static var defaultResolverSpecification: Specification { get }
}

public protocol AppUnionValueCasesProviding: RawRepresentable where RawValue == String {
    associatedtype UnionValue: AppUnionValue
}

public protocol AppUnionValue: _IntentValueRepresentable {
    associatedtype Cases: AppUnionValueCasesProviding
}

@attached(
    extension, conformances: _IntentValueRepresentable, AppUnionValue, names: arbitrary)
public macro UnionValue() =
    #externalMacro(module: "AppIntentsMacros", type: "_UnionValueMacro")
