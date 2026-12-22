import Foundation
import SwiftData

enum Kind: String, Codable { case a, b }
struct Place: Codable { var x = 1 }

@Model final class Empty { init() {} }

@Model final class Properties {
    var number = 1
    var text: String = "a"
    var date: Date
    var optional: Int?
    var optionalWithValue: Swift.Int? = 1
    var unwrapped: String!
    var generic: Optional<Int>
    var kind = Kind.a
    var optionalKind: Kind? = Kind.b
    var place: Place = Place(x: 2)
    var list: [Int] = [1, 2]
    var map: [String: Int] = [:]
    var flag: Bool = !true
    var negative: Double = -1e3
    var call: Date = Date(timeIntervalSince1970: 0).addingTimeInterval(1)
    let constant = 1
    let constantType: Int = 1
    let later: Int
    var observed: Int = 1 { willSet {} didSet {} }
    nonisolated(unsafe) var unsafe: Int = 1
    init(date: Date) {
        self.date = date
        generic = nil
        later = 1
    }
}

@Model final class Names {
    var `class`: String = ""
    var `in`: Int?
    var ünï: Int = 1
    var id: String = ""
    var hashValue = 1
    var persistentModelID: String = ""
    var hasChanges = 1
    var isDeleted = true
    var modelContext = 1
    var schemaMetadata = 1
    var backingData = 1
    init() {}
}

@Model final class NotStored {
    @Transient var transient = 1
    @Transient var transientOptional: Int?
    @Transient let transientConstant: Int = 1
    @Transient var transientComputed: Int { 1 }
    @Transient static var transientStatic: Int { 1 }
    @Transient lazy var transientLazy: Int = 1
    @Transient func transientFunction() {}
    @Attribute(.unique) @Transient var both = 1
    @Transient var description = ""
    var computed: Int { 1 }
    var getter: Int { get { 1 } }
    var getterAndSetter: Int {
        get { 1 }
        set {}
    }
    static let shared = 1
    class var type: Int { 1 }
    var (first, second) = (1, 2)
    subscript(index: Int) -> Int { index }
    func function() {}
    enum Nested { case a }
    #if !NEVER
        var inCondition = 1
    #endif
    deinit {}
    init() {}
}

@Model final class Attributes {
    @Attribute var plain: Int = 1
    @Attribute() var parentheses: Int = 1
    @Attribute(.unique) var unique: String
    @Attribute(.unique, .spotlight, originalName: "old", hashModifier: "h") var many: String?
    @Attribute(.externalStorage) var data: Data?
    @Attribute(.allowsCloudEncryption) let constant = 1
    @Attribute(.ephemeral) var ephemeral = 1
    @Attribute(.ephemeral) var ephemeralOptional: Int?
    @Attribute(.transformable(by: "x")) var transformable: [Int] = []
    @Attribute(.unique, .transformable(by: "x")) var transformableLater: [Int]
    @Attribute(Schema.Attribute.Option.transformable(by: "x")) var transformableLong: [Int]?
    @Attribute(originalName: ".transformable") var transformableText: [Int] = [1]
    init() {
        unique = ""
        transformableLater = []
    }
}

@Model final class Owner {
    @Relationship var plain: Pet?
    @Relationship() var parentheses: Pet?
    @Relationship(
        deleteRule: .cascade, minimumModelCount: 1, maximumModelCount: 2, originalName: "x",
        inverse: \Pet.owner, hashModifier: "h") var pets: [Pet]
    @Relationship @Transient var transient: Pet?
    var other: Pet?
    init() { pets = [] }
}
@Model final class Pet {
    var owner: Owner?
    init() {}
}

@Model final class Constraints {
    #Unique<Constraints>([\.a], [\.a, \.b], [\.b, \.a])
    #Index<Constraints>([\.a], [\.b, \.a])
    var a = 1
    let b: Int = 1
    init() {}
}
@Model final class OnlyUnique {
    #Unique([\OnlyUnique.a])
    var a = 1
    init() {}
}
@Model final class OnlyIndex {
    #Index<OnlyIndex>(.binary([\.a]), .rtree([\.b, \.a]))
    var a = 1
    var b = 1
    init() {}
}
@Model final class EmptyUnique {
    #Unique<EmptyUnique>([])
    var a = 1
    init() {}
}

@Model public final class PublicModel {
    public private(set) var a = 1
    private var b = 1
    public init() {}
}
@Model package class PackageModel {
    package var a = 1
    package init() {}
}
@Model fileprivate class FilePrivateModel {
    var a = 1
    init() {}
}
@Model private class PrivateModel {
    var a = 1
    init() {}
}
@Model internal class InternalModel {
    var a = 1
    init() {}
}
@Model nonisolated final class NonisolatedModel {
    var a = 1
    init() {}
}
@SwiftData.Model final class LongName {
    @SwiftData.Attribute(.unique) var a: Int = 1
    init() {}
}

@available(iOS 18, *) @available(macOS 15, *) @Model final class Available {
    var a = 1
    init() {}
}
@Model @available(iOS 18, *) final class AvailableAfter {
    var a = 1
    init() {}
}

struct Outer {
    struct Inner {
        @Model final class Nested {
            #Unique<Nested>([\.a])
            var a = 1
            init() {}
        }
    }
}
extension Outer {
    @Model final class InExtension {
        var a = 1
        init() {}
    }
}

@Model final class Conforming: Hashable, Identifiable {
    var a = 1
    init?(a: Int) { nil }
    convenience init(b: Int) { self.init() }
    init() {}
}

@Model class Base {
    var a = 1
    init() {}
}
@available(iOS 26, *) @Model class Subclass: Base {
    #Index<Subclass>([\.b])
    var b = 1
    override init() { super.init() }
}
@available(iOS 26.1, macOS 26, macCatalyst 17, *) @available(swift 5.9)
@Model final class SubclassOfSubclass: Subclass {
    var c = 1
    override init() { super.init() }
}
class Plain {}
@Model final class SubclassOfPlain: Plain {
    var a = 1
    override init() {}
}

@ModelActor actor Worker {}
@ModelActor public actor PublicWorker {}
@ModelActor private actor PrivateWorker { init() { fatalError() } }
@available(iOS 18, *) @ModelActor actor AvailableWorker {}
extension Outer { @ModelActor actor NestedWorker {} }
