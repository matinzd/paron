// The part of SwiftData that a file gets when it imports SwiftUI too.
@_exported import SwiftData
import SwiftUI

public struct Query<Element: PersistentModel, Result> {
    public var wrappedValue: Result { fatalError() }
    public init() where Result == [Element] {}
    public init(
        filter: Predicate<Element>? = nil, sort: [SortDescriptor<Element>] = [],
        transaction: Transaction? = nil
    ) where Result == [Element] {}
    public init<Value>(
        filter: Predicate<Element>? = nil, sort: KeyPath<Element, Value>, order: SortOrder = .forward,
        transaction: Transaction? = nil
    ) where Result == [Element] {}
    public init<Value>(
        filter: Predicate<Element>? = nil, sort: KeyPath<Element, Value>, order: SortOrder = .forward,
        animation: Animation
    ) where Result == [Element] {}
    public init(_ descriptor: FetchDescriptor<Element>, transaction: Transaction? = nil)
    where Result == [Element] {}
    public init<Value>(
        filter: Predicate<Element>? = nil, sort: KeyPath<Element, Value>, order: SortOrder = .forward,
        transaction: Transaction? = nil, sectionBy: KeyPath<Element, String>
    ) where Result == SectionedResults<Element, String> {}
}

@attached(accessor) @attached(peer, names: prefixed(`_`))
public macro Query() = #externalMacro(module: "SwiftDataMacros", type: "QueryMacro")
@attached(accessor) @attached(peer, names: prefixed(`_`))
public macro Query<Element: PersistentModel>(
    filter: Predicate<Element>? = nil, sort: [SortDescriptor<Element>] = [],
    transaction: Transaction? = nil
) = #externalMacro(module: "SwiftDataMacros", type: "QueryMacro")
@attached(accessor) @attached(peer, names: prefixed(`_`))
public macro Query<Value, Element: PersistentModel>(
    filter: Predicate<Element>? = nil, sort: KeyPath<Element, Value>, order: SortOrder = .forward,
    transaction: Transaction? = nil
) = #externalMacro(module: "SwiftDataMacros", type: "QueryMacro")
@attached(accessor) @attached(peer, names: prefixed(`_`))
public macro Query<Value, Element: PersistentModel>(
    filter: Predicate<Element>? = nil, sort: KeyPath<Element, Value>, order: SortOrder = .forward,
    animation: Animation
) = #externalMacro(module: "SwiftDataMacros", type: "QueryMacro")
@attached(accessor) @attached(peer, names: prefixed(`_`))
public macro Query<Element: PersistentModel>(
    _ descriptor: FetchDescriptor<Element>, transaction: Transaction? = nil
) = #externalMacro(module: "SwiftDataMacros", type: "QueryMacro")
@attached(accessor) @attached(peer, names: prefixed(`_`))
public macro Query<Value, Element: PersistentModel>(
    filter: Predicate<Element>? = nil, sort: KeyPath<Element, Value>, order: SortOrder = .forward,
    transaction: Transaction? = nil, sectionBy: KeyPath<Element, String>
) = #externalMacro(module: "SwiftDataMacros", type: "QueryMacro")
