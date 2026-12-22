// What the macros of SwiftUI need from it, and nothing more. The real one is in Apple's SDK,
// so a test cannot use it.
@_exported import Foundation

@propertyWrapper public struct Binding<Value> {
    public var wrappedValue: Value
    public var projectedValue: Binding<Value> { self }
    init(value: Value) { wrappedValue = value }
    public static func constant(_ value: Value) -> Binding<Value> { Binding(value: value) }
}

@propertyWrapper public struct State<Value> {
    private var value: Value
    public init(wrappedValue: Value) { value = wrappedValue }
    public init(initialValue: Value) { value = initialValue }
    public var wrappedValue: Value {
        get { value }
        nonmutating set {}
    }
    public var projectedValue: Binding<Value> { Binding(value: value) }

    public static func _makeStorage(_ value: @escaping () -> Value) -> LazyState<Value> {
        LazyState(wrappedValue: value())
    }
    public static func _makeStorage(initialValue: Value) -> LazyState<Value> {
        LazyState(wrappedValue: initialValue)
    }
}

public struct LazyState<Value> {
    var value: Value
    init(wrappedValue: Value) { value = wrappedValue }
    public var wrappedValue: Value {
        get { value }
        nonmutating set {}
    }
    public var projectedValue: Binding<Value> { Binding(value: value) }
}

public func _stateNil<T>(of _: () -> T) -> T? { nil }

@attached(accessor, names: named(init), named(get), named(set))
@attached(peer, names: prefixed(`_`), prefixed(__), prefixed(`$`))
public macro State() = #externalMacro(module: "SwiftUIMacros", type: "StateMacro")
@attached(accessor, names: named(init), named(get), named(set))
@attached(peer, names: prefixed(`_`), prefixed(__), prefixed(`$`))
public macro State<Value>(initialValue: Value) =
    #externalMacro(module: "SwiftUIMacros", type: "StateMacro")
@attached(accessor, names: named(init), named(get), named(set))
@attached(peer, names: prefixed(`_`), prefixed(__), prefixed(`$`))
public macro State<Value>(wrappedValue: Value) =
    #externalMacro(module: "SwiftUIMacros", type: "StateMacro")
@attached(accessor, names: named(init), named(get), named(set))
public macro _StatePropertyWrapperStorage(initialValue: String) =
    #externalMacro(module: "SwiftUIMacros", type: "StatePropertyWrapperStorageMacro")
@attached(accessor, names: named(init), named(get), named(set))
public macro _StatePropertyWrapperStorage() =
    #externalMacro(module: "SwiftUIMacros", type: "StatePropertyWrapperStorageMacro")
@attached(accessor, names: named(get))
public macro _StateInitialStoredValue(_ initialValue: String) =
    #externalMacro(module: "SwiftUIMacros", type: "StateInitialStoredValueMacro")
@attached(accessor, names: named(get))
public macro _StateProjectedValue() =
    #externalMacro(module: "SwiftUIMacros", type: "StateProjectedValueMacro")
@attached(accessor, names: named(get))
public macro _PropertyWrapperProjectedValue() =
    #externalMacro(module: "SwiftUIMacros", type: "ProjectedValueMacro")

public protocol EnvironmentKey {
    associatedtype Value
    static var defaultValue: Value { get }
}
public protocol TransactionKey {
    associatedtype Value
    static var defaultValue: Value { get }
}
public protocol ContainerValueKey {
    associatedtype Value
    static var defaultValue: Value { get }
}

@attached(accessor) @attached(peer, names: prefixed(__Key_))
public macro Entry() = #externalMacro(module: "SwiftUIMacros", type: "EntryMacro")
@attached(accessor)
public macro __EntryDefaultValue() =
    #externalMacro(module: "SwiftUIMacros", type: "EntryDefaultValueMacro")
@freestanding(expression)
public macro _SwiftUIEntryTypeCheck<T>(
    _ type: T.Type, macroName: String, propertyName: String
) -> Void = #externalMacro(module: "SwiftUIMacros", type: "EntryTypeCheckMacro")
@freestanding(expression)
public macro _SwiftUIEntryTypeCheck<T: AnyObject>(
    _ type: T.Type, macroName: String, propertyName: String
) -> Void = #externalMacro(module: "SwiftUIMacros", type: "EntryTypeCheckClassMacro")
@freestanding(expression)
public macro _SwiftUIEntryTypeCheck<T: AnyObject>(
    _ type: T?.Type, macroName: String, propertyName: String
) -> Void = #externalMacro(module: "SwiftUIMacros", type: "EntryTypeCheckClassMacro")

public struct Animation { public static let `default` = Animation() }

public protocol VectorArithmetic: AdditiveArithmetic {}
extension Double: VectorArithmetic {}
extension CGFloat: VectorArithmetic {}
public protocol Animatable {
    associatedtype AnimatableData: VectorArithmetic
    var animatableData: AnimatableData { get set }
}
public struct EmptyAnimatableData: VectorArithmetic {
    public static var zero: EmptyAnimatableData { EmptyAnimatableData() }
    public static func + (a: Self, b: Self) -> Self { a }
    public static func - (a: Self, b: Self) -> Self { a }
}
public struct AnimatablePair<First: VectorArithmetic, Second: VectorArithmetic>: VectorArithmetic {
    public var first: First
    public var second: Second
    public init(_ first: First, _ second: Second) { (self.first, self.second) = (first, second) }
    public init(_ first: First.Type, _ second: Second.Type) { self.init(.zero, .zero) }
    public static var zero: Self { Self(.zero, .zero) }
    public static func + (a: Self, b: Self) -> Self { a }
    public static func - (a: Self, b: Self) -> Self { a }
}
public struct AnimatableValues<each Value: VectorArithmetic>: VectorArithmetic {
    public var value: (repeat each Value)
    public init(_ value: repeat each Value) { self.value = (repeat each value) }
    public init(_ type: repeat (each Value).Type) { value = (repeat (each Value).zero) }
    public static var zero: Self { Self(repeat (each Value).zero) }
    public static func + (a: Self, b: Self) -> Self { a }
    public static func - (a: Self, b: Self) -> Self { a }
    public static func == (a: Self, b: Self) -> Bool { true }
}
public struct Angle: Animatable {
    public static let zero = Angle()
    public var animatableData = 0.0
}

extension Animatable {
    public static subscript<T: VectorArithmetic>(_animatableType _: KeyPath<Self, T>) -> T.Type {
        T.self
    }
    @_disfavoredOverload
    public static subscript<T: Animatable>(
        _animatableType _: KeyPath<Self, T>
    ) -> T.AnimatableData.Type { T.AnimatableData.self }
    @_disfavoredOverload
    public static subscript<T>(_animatableType _: KeyPath<Self, T>) -> T.Type { T.self }
    public subscript<T: VectorArithmetic>(_animatableValue path: WritableKeyPath<Self, T>) -> T {
        get { self[keyPath: path] }
        set { self[keyPath: path] = newValue }
    }
    public subscript<T: VectorArithmetic>(
        _animatableValue path: ReferenceWritableKeyPath<Self, T>
    ) -> T {
        get { self[keyPath: path] }
        nonmutating set { self[keyPath: path] = newValue }
    }
    @_disfavoredOverload
    public subscript<T: Animatable>(
        _animatableValue path: WritableKeyPath<Self, T>
    ) -> T.AnimatableData {
        get { self[keyPath: path].animatableData }
        set { self[keyPath: path].animatableData = newValue }
    }
    @_disfavoredOverload
    public subscript<T>(_animatableValue path: WritableKeyPath<Self, T>) -> EmptyAnimatableData {
        get { .zero }
        nonmutating set {}
    }
}

// The SDK picks one of the two by the version of iOS, which this machine does not have.
#if BEFORE_IOS_26
    public typealias AnimatableKind = AnimatablePair<EmptyAnimatableData, EmptyAnimatableData>
    @freestanding(declaration)
    public macro _SwiftUIAnimatableDataProperty(
        animatableMacroContext: String, kind: AnimatableKind
    ) = #externalMacro(module: "SwiftUIMacros", type: "AnimatablePairDataPropertyMacro")
#else
    public typealias AnimatableKind = AnimatableValues< >
    @freestanding(declaration)
    public macro _SwiftUIAnimatableDataProperty(
        animatableMacroContext: String, kind: AnimatableKind
    ) = #externalMacro(module: "SwiftUIMacros", type: "AnimatableValuesDataPropertyMacro")
#endif
public func _animatableMacroKind() -> AnimatableKind { .zero }

@attached(extension, conformances: Animatable) @attached(member, names: named(animatableData))
public macro Animatable() = #externalMacro(module: "SwiftUIMacros", type: "AnimatableValuesMacro")
@attached(accessor, names: named(willSet))
public macro AnimatableIgnored() =
    #externalMacro(module: "SwiftUIMacros", type: "AnimatableIgnoredMacro")
@attached(accessor)
public macro _AnimatableData() =
    #externalMacro(module: "SwiftUIMacros", type: "AnimatableValuesDataMacro")
@attached(accessor)
public macro _AnimatablePairData() =
    #externalMacro(module: "SwiftUIMacros", type: "AnimatablePairDataMacro")
@freestanding(expression)
public macro _SwiftUIAnimatableProperty<T: VectorArithmetic>(_ type: T.Type) -> T.Type =
    #externalMacro(module: "SwiftUIMacros", type: "AnimatablePropertyMacro")
@freestanding(expression)
public macro _SwiftUIAnimatableProperty<T>(_ type: T.Type) -> EmptyAnimatableData.Type =
    #externalMacro(module: "SwiftUIMacros", type: "InvalidAnimatablePropertyMacro")
