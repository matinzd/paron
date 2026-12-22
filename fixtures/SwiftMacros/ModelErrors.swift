import Foundation
import SwiftData

@Model struct AStruct { var a = 1 }
@Model actor AnActor { var a = 1 }
@Model final class Generic<T> {
    var a = 1
    init() {}
}
@available(iOS 17, *) @MainActor @Model final class GenericWithoutInit<T: Hashable, U> { var a = 1 }
@available(iOS 17, *) @Model final class WithoutInit { var a = 1 }
@Model final class InitInCondition {
    #if !NEVER
        init() {}
    #endif
}

enum Kind: Codable { case a }
struct Place: Codable { var x = 1 }

@Model final class Values {
    var description: String = ""
    var kind: Kind = .a
    var optionalKind: Kind? = .a
    var date: Date = .now
    var later: Date = .now.addingTimeInterval(1)
    var pi: Double = .pi * 2
    @available(*, deprecated) var made: Date = .init()
    init() {}
}
@Model final class ConstantDescription {
    let description = ""
    init() {}
}

@Model final class Transients {
    @Transient var a: Int
    @Transient let b: Int
    @Transient var c: Optional<Int>
    @Transient var d: Int { didSet {} }
    @available(*, deprecated) @Transient var e: Int
    @Transient var fine: Int?
    init() { fatalError() }
}

@Model final class Attributes {
    @Attribute(.unique) var computed: Int { 1 }
    @Relationship var computedToo: Pet? { nil }
    @Attribute(.unique) static var shared: Int { 1 }
    @Attribute(.unique) func function() {}
    @Relationship func functionToo() {}
    @Attribute(.ephemeral) var ephemeral: Int
    @available(*, deprecated) @Attribute(.unique, .ephemeral) var ephemeralToo: Int
    @Attribute(.unique) @Relationship var both: Pet?
    @available(*, deprecated) @Relationship @Attribute(.unique) var bothToo: Pet?
    init() { fatalError() }
}
@Model final class Pet { init() {} }

struct NotAClass {
    @Attribute(.unique) var a: Int = 1
    @Relationship var b: Int = 1
    @Attribute(.unique) func function() {}
    @Attribute(.unique) var computed: Int { 1 }
    @Transient var c: Int
}
struct NotAClassToo {
    #Unique<Pet>([\.persistentModelID])
}
enum NotAClassEither {
    #Index<Pet>([\.persistentModelID])
}
class NotAModel {
    @Attribute(.unique) var a: Int = 1
    #Unique<Pet>([\.persistentModelID])
    #Index<Pet>([\.persistentModelID])
}

@Model final class Twice {
    #Unique<Twice>([\.a])
    #Index<Twice>([\.a])
    #Unique<Twice>([\.b])
    #Index<Twice>([\.b])
    var a = 1
    var b = 1
    init() {}
}
@Model final class Duplicates {
    #Unique<Duplicates>([\.a], [\.a, \.b], [\.a])
    #Index<Duplicates>(.binary([\.a]), .rtree([\.a]))
    var a = 1
    var b = 1
    init() {}
}
@Model final class OfAnother {
    #Unique<Twice>([\.a])
    #Index<Twice>([\.a])
    var a = 1
    init() {}
}
enum Names {
    @Model final class LongName {
        #Unique<Names.LongName>([\.a])
        var a = 1
        init() {}
    }
}
@Model final class NoList {
    static let paths: [PartialKeyPath<NoList>] = []
    #Unique<NoList>(paths)
    #Index<NoList>(paths)
    var a = 1
    init() {}
}
@Model final class NotStoredKeys {
    #Unique<NotStoredKeys>([\.transient], [\.a, \.computed], [\.shared], [\.persistentModelID])
    #Index<NotStoredKeys>([\.transient], [\.a, \.computed], [\NotStoredKeys.place.x])
    var a = 1
    var place = Place()
    @Transient var transient = 1
    var computed: Int { 1 }
    static var shared: Int { 1 }
    init() {}
}
@Model final class NotStoredKeysToo {
    #Unique<NotStoredKeysToo>([\.text.count], [\.text.count])
    #Index<NotStoredKeysToo>(.binary([\.transient, \.computed]))
    var text = "a"
    @Transient var transient = 1
    var computed: Int { 1 }
    init() {}
}

@Model class Base {
    var a = 1
    init() {}
}
@Model final class NoAvailability: Base {
    var b = 1
    override init() { super.init() }
}
@available(iOS 17, *) @Model final class TooEarly: Base {
    var b = 1
    override init() { super.init() }
}
@available(iOS 26, macOS 15, watchOS 11, tvOS 18, visionOS 1, *) @Model final class SomeTooEarly: Base {
    var b = 1
    override init() { super.init() }
}
@available(iOS 18, *) @available(iOS 26, *) @Model final class OneTooEarly: Base {
    var b = 1
    override init() { super.init() }
}
@available(iOS, introduced: 26) @Model final class Introduced: Base {
    var b = 1
    override init() { super.init() }
}
@available(swift 5.9) @available(*, deprecated) @Model final class OnlySwift: Base {
    var b = 1
    override init() { super.init() }
}
@available(iOS 26, *) enum OuterOnly {
    @Model final class Inner: Base {
        var b = 1
        override init() { super.init() }
    }
}
@available(iOS 26, *) @Model final class SubclassWithoutInit: Base {}
