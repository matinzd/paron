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

public struct IntentFile: _IntentValue, Sendable {}
/// The real one is `UTType`.
public enum FileType: Sendable {
    case audio, image, item
}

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

@propertyWrapper
public struct EntityProperty<Value>: @unchecked Sendable {
    public typealias Attribute = PartialKeyPath<CSSearchableItemAttributeSet>

    public init() {}
    public init(title: LocalizedStringResource) {}
    public var wrappedValue: Value {
        get { fatalError() }
        nonmutating set {}
    }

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

// MARK: - Intents

public protocol IntentResult {}
public struct EmptyResult: IntentResult {}
extension IntentResult where Self == EmptyResult {
    public static func result() -> EmptyResult { EmptyResult() }
}

public protocol AppIntent {
    associatedtype PerformResult: IntentResult
    static var title: LocalizedStringResource { get }
    init()
    func perform() async throws -> PerformResult
}

@propertyWrapper
public struct IntentParameter<Value>: @unchecked Sendable {
    public init() {}
    public init(supportedContentTypes: [FileType]) {}
    public var wrappedValue: Value {
        get { fatalError() }
        nonmutating set {}
    }
}

extension AppIntent {
    public typealias Parameter = IntentParameter
}

extension AppEntity {
    public typealias Property = EntityProperty
}

public protocol OpenIntent: AppIntent {
    associatedtype Target
    var target: Target { get set }
}
public protocol DeleteIntent: AppIntent {
    associatedtype Entity
    var entities: [Entity] { get set }
}
public protocol AudioPlaybackIntent: AppIntent {}
public protocol AudioRecordingIntent: AppIntent {}
public protocol LiveActivityIntent: AppIntent {}
public protocol URLRepresentableIntent: AppIntent {}
public protocol FileEntity: AppEntity {}
public protocol UniqueAppEntity: AppEntity {}
public protocol URLRepresentableEntity: AppEntity {}

public enum StringSearchScope: Sendable { case general }
public struct StringSearchCriteria: Sendable {}
public protocol ShowInAppSearchResultsIntent: AppIntent {
    static var searchScopes: [StringSearchScope] { get }
    var criteria: StringSearchCriteria { get set }
}

// MARK: - Schemas

public protocol AssistantSchemaIntent: AppIntent {}
public protocol AssistantSchemaEntity: AppEntity {}
public protocol AssistantSchemaEnum: AppEnum {}
extension AssistantSchemaIntent {
    public static var title: LocalizedStringResource { "" }
}
extension AssistantSchemaEntity {
    public static var typeDisplayRepresentation: TypeDisplayRepresentation { "" }
}
extension AssistantSchemaEnum {
    public static var typeDisplayRepresentation: TypeDisplayRepresentation { "" }
}

public protocol AppSchemaIntent {}
public protocol AppSchemaEntity {}
public protocol AppSchemaEnum {}
public enum AssistantSchemas {
    public protocol Intent {}
    public protocol Entity {}
    public protocol Enum {}
}
public struct AssistantSchema: Sendable {
    public init(_ schema: some AssistantSchemas.Intent) {}
    public init(_ schema: some AssistantSchemas.Entity) {}
    public init(_ schema: some AssistantSchemas.Enum) {}
}

/// Each domain, with the schemas that the examples use.
public struct IntentDomain: AppSchemaIntent, AssistantSchemas.Intent {
    public var addImageToPage: Self { self }
    public var createAlbum: Self { self }
    public var deleteAlbum: Self { self }
    public var openAlbum: Self { self }
    public var openAsset: Self { self }
    public var search: Self { self }
    public var playAudio: Self { self }
    public var sendMessage: Self { self }
    public var updateAsset: Self { self }
}
public struct EntityDomain: AppSchemaEntity, AssistantSchemas.Entity {
    public var album: Self { self }
    public var entry: Self { self }
}
public struct EnumDomain: AppSchemaEnum, AssistantSchemas.Enum {
    public var albumType: Self { self }
    public var filterType: Self { self }
}
public enum AppSchema {
    public typealias Intent = IntentDomain
    public typealias Enum = EnumDomain
}
extension AssistantSchemas {
    public typealias IntentSchema = IntentDomain
    public typealias EnumSchema = EnumDomain
}
extension IntentDomain {
    public static var photos: Self { Self() }
}
extension EnumDomain {
    public static var photos: Self { Self() }
}
extension AppSchemaIntent where Self == IntentDomain {
    public static var audio: Self { Self() }
    public static var messages: Self { Self() }
    public static var photos: Self { Self() }
}
extension AppSchemaEntity where Self == EntityDomain {
    public static var journal: Self { Self() }
    public static var photos: Self { Self() }
}
extension AppSchemaEnum where Self == EnumDomain {
    public static var photos: Self { Self() }
}
extension AssistantSchemas.Intent where Self == IntentDomain {
    public static var photos: Self { Self() }
    public static var wordProcessor: Self { Self() }
}
extension AssistantSchemas.Entity where Self == EntityDomain {
    public static var photos: Self { Self() }
}
extension AssistantSchemas.Enum where Self == EnumDomain {
    public static var photos: Self { Self() }
}

@attached(memberAttribute)
@attached(
    extension,
    conformances: AppIntent, AssistantSchemaIntent, ShowInAppSearchResultsIntent, OpenIntent,
    DeleteIntent, AudioPlaybackIntent, AudioRecordingIntent, LiveActivityIntent,
    URLRepresentableIntent, names: named(__appSchemaIntent))
public macro AppIntent<T: AppSchemaIntent>(schema: T) =
    #externalMacro(module: "AppIntentsMacros", type: "AppIntentMacro")

@attached(memberAttribute)
@attached(
    extension,
    conformances: AppEntity, AssistantSchemaEntity, FileEntity, UniqueAppEntity,
    URLRepresentableEntity, names: named(__appSchemaEntity))
public macro AppEntity<T: AppSchemaEntity>(schema: T) =
    #externalMacro(module: "AppIntentsMacros", type: "AppEntityMacro")

@attached(
    extension, conformances: AppEnum, AssistantSchemaEnum, names: named(__appSchemaEnum))
public macro AppEnum<T: AppSchemaEnum>(schema: T) =
    #externalMacro(module: "AppIntentsMacros", type: "AppEnumMacro")

@attached(memberAttribute)
@attached(
    extension, conformances: AssistantSchemaIntent, ShowInAppSearchResultsIntent,
    names: named(__assistantSchemaIntent))
public macro AssistantIntent<T: AssistantSchemas.Intent>(schema: T) =
    #externalMacro(module: "AppIntentsMacros", type: "AssistantIntentMacros")

@attached(memberAttribute)
@attached(
    extension, conformances: AppEntity, AssistantSchemaEntity,
    names: named(__assistantSchemaEntity))
public macro AssistantEntity<T: AssistantSchemas.Entity>(schema: T) =
    #externalMacro(module: "AppIntentsMacros", type: "AssistantEntityMacros")

@attached(extension, conformances: AssistantSchemaEnum, names: named(__assistantSchemaEnum))
public macro AssistantEnum<T: AssistantSchemas.Enum>(schema: T) =
    #externalMacro(module: "AppIntentsMacros", type: "AssistantEnumMacros")
