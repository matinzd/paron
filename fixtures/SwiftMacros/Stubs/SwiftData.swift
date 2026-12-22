// What the macros of SwiftData need from it, and nothing more. The real one is in Apple's SDK,
// so a test cannot use it.
@_exported import Foundation
@_exported import Observation

public struct PersistentIdentifier: Hashable, Codable, Sendable {}

public protocol PersistentModel: AnyObject, Observable, Hashable, Identifiable {
    associatedtype Root: PersistentModel = Self
    init(backingData: any BackingData<Self>)
    var persistentBackingData: any BackingData<Self> { get set }
    static var schemaMetadata: [Schema.PropertyMetadata] { get }
}

extension PersistentModel {
    public static func createBackingData<P: PersistentModel>() -> some BackingData<P> {
        Values<P>()
    }
    public var persistentModelID: PersistentIdentifier { PersistentIdentifier() }
    public var id: PersistentIdentifier { persistentModelID }
    public func getValue<Value>(forKey key: KeyPath<Self, Value>) -> Value {
        fatalError()
    }
    public func getTransformableValue<Value>(forKey key: KeyPath<Self, Value>) -> Value {
        fatalError()
    }
    public func setValue<Value>(forKey key: KeyPath<Self, Value>, to value: Value) {}
    public func setTransformableValue<Value>(forKey key: KeyPath<Self, Value>, to value: Value) {}
    public static func == (a: Self, b: Self) -> Bool { a === b }
    public func hash(into hasher: inout Hasher) {}
}

public protocol BackingData<Model> { associatedtype Model: PersistentModel }
extension BackingData {
    public func setValue<Value>(forKey key: KeyPath<Model, Value>, to value: Value) {}
    public func setTransformableValue<Value>(forKey key: KeyPath<Model, Value>, to value: Value) {}
    public func _generateCurrentClassBackingData<Class: PersistentModel>() -> any BackingData<Class> {
        Values<Class>()
    }
    public func _superClassBackingData<Super: PersistentModel>(
        of type: any PersistentModel.Type
    ) -> any BackingData<Super> { Values<Super>() }
}
struct Values<Model: PersistentModel>: BackingData {}

public final class Schema {
    public let encodingVersion = 1
    public struct PropertyMetadata {
        public init(name: String, keypath: AnyKeyPath, defaultValue: Any? = nil, metadata: Any? = nil) {}
    }
    public final class Attribute {
        public struct Option {
            public static var unique: Option { Option() }
            public static var spotlight: Option { Option() }
            public static var externalStorage: Option { Option() }
            public static var allowsCloudEncryption: Option { Option() }
            public static var ephemeral: Option { Option() }
            public static func transformable(by name: String) -> Option { Option() }
        }
        public init(_ options: Option..., originalName: String? = nil, hashModifier: String? = nil) {}
    }
    public final class Relationship {
        public enum DeleteRule { case nullify, cascade }
        public struct Option {}
        public init(
            _ options: Option..., deleteRule: DeleteRule = .nullify, minimumModelCount: Int? = 0,
            maximumModelCount: Int? = 0, originalName: String? = nil, inverse: AnyKeyPath? = nil,
            hashModifier: String? = nil
        ) {}
    }
    public final class Unique<T: PersistentModel> {
        public init(_ constraints: [PartialKeyPath<T>]...) {}
    }
    public final class Index<T: PersistentModel> {
        public enum Types<Model: PersistentModel> {
            case binary([PartialKeyPath<Model>])
            case rtree([PartialKeyPath<Model>])
        }
        public init(_ indices: Types<T>...) {}
        public init(_ indices: [PartialKeyPath<T>]...) {}
    }
}

public final class ModelContainer: Sendable {}
public final class ModelContext { public init(_ container: ModelContainer) {} }
public protocol ModelExecutor: SerialExecutor {}
public final class DefaultSerialModelExecutor: ModelExecutor {
    public init(modelContext: ModelContext) {}
    public func enqueue(_ job: consuming ExecutorJob) {}
}
public protocol ModelActor: Actor {
    nonisolated var modelContainer: ModelContainer { get }
    nonisolated var modelExecutor: any ModelExecutor { get }
}
extension ModelActor {
    public nonisolated var unownedExecutor: UnownedSerialExecutor {
        modelExecutor.asUnownedSerialExecutor()
    }
}

@attached(member, conformances: Observable, PersistentModel, Sendable, names: named(_$backingData), named(persistentBackingData), named(schemaMetadata), named(init), named(_$observationRegistrar), named(_SwiftDataNoType), named(access), named(withMutation))
@attached(memberAttribute)
@attached(extension, conformances: Observable, PersistentModel, Sendable)
public macro Model() = #externalMacro(module: "SwiftDataMacros", type: "PersistentModelMacro")
@attached(member, names: named(modelExecutor), named(modelContainer), named(init))
@attached(extension, conformances: ModelActor)
public macro ModelActor() =
    #externalMacro(module: "SwiftDataMacros", type: "PersistentModelActorMacro")
@attached(peer)
public macro Attribute(
    _ options: Schema.Attribute.Option..., originalName: String? = nil, hashModifier: String? = nil
) = #externalMacro(module: "SwiftDataMacros", type: "AttributePropertyMacro")
@attached(peer)
public macro Relationship(
    _ options: Schema.Relationship.Option..., deleteRule: Schema.Relationship.DeleteRule = .nullify,
    minimumModelCount: Int? = 0, maximumModelCount: Int? = 0, originalName: String? = nil,
    inverse: AnyKeyPath? = nil, hashModifier: String? = nil
) = #externalMacro(module: "SwiftDataMacros", type: "RelationshipPropertyMacro")
@attached(peer)
public macro Transient() =
    #externalMacro(module: "SwiftDataMacros", type: "TransientPropertyMacro")
@freestanding(declaration)
public macro Unique<T: PersistentModel>(_ constraints: [PartialKeyPath<T>]...) =
    #externalMacro(module: "SwiftDataMacros", type: "UniqueConstraintsMacro")
@freestanding(declaration)
public macro Index<T: PersistentModel>(_ indices: Schema.Index<T>.Types<T>...) =
    #externalMacro(module: "SwiftDataMacros", type: "IndexMacro")
@freestanding(declaration)
public macro Index<T: PersistentModel>(_ indices: [PartialKeyPath<T>]...) =
    #externalMacro(module: "SwiftDataMacros", type: "IndexMacro")
@attached(accessor, names: named(init), named(get), named(set))
@attached(peer, names: prefixed(`_`))
public macro _PersistedProperty() =
    #externalMacro(module: "SwiftDataMacros", type: "PersistedPropertyMacro")
@attached(accessor, names: named(init), named(get), named(set))
@attached(peer, names: prefixed(`_`))
public macro _TransformablePersistedProperty() =
    #externalMacro(module: "SwiftDataMacros", type: "TransformablePersistedPropertyMacro")

public struct FetchDescriptor<T: PersistentModel> { public init() {} }
public struct ResultsSection<Element, Name>: Identifiable { public var id: Int { 1 } }
public struct SectionedResults<Element, Name>: RandomAccessCollection {
    public var startIndex: Int { 0 }
    public var endIndex: Int { 0 }
    public subscript(index: Int) -> ResultsSection<Element, Name> { fatalError() }
}
