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
