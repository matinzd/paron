//
//  Alpha+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias AlphaCoreDataPropertiesSet = NSSet

extension Alpha {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<Alpha> {
        return NSFetchRequest<Alpha>(entityName: "GenA")
    }

    @NSManaged nonisolated public var tInteger16: Int16
    @NSManaged nonisolated public var tInteger32: Int32
    @NSManaged nonisolated public var tInteger64: Int64
    @NSManaged nonisolated public var tDecimal: NSDecimalNumber?
    @NSManaged nonisolated public var tDouble: Double
    @NSManaged nonisolated public var tFloat: Float
    @NSManaged nonisolated public var tString: String?
    @NSManaged nonisolated public var tBoolean: Bool
    @NSManaged nonisolated public var tDate: Date?
    @NSManaged nonisolated public var tBinary: Data?
    @NSManaged nonisolated public var tUUID: UUID?
    @NSManaged nonisolated public var tURI: URL?
    @NSManaged nonisolated public var tTransformable: NSObject?
    @NSManaged nonisolated public var sInteger16: Int16
    @NSManaged nonisolated public var sInteger32: Int32
    @NSManaged nonisolated public var sInteger64: Int64
    @NSManaged nonisolated public var sDecimal: NSDecimalNumber?
    @NSManaged nonisolated public var sDouble: Double
    @NSManaged nonisolated public var sFloat: Float
    @NSManaged nonisolated public var sString: String?
    @NSManaged nonisolated public var sBoolean: Bool
    @NSManaged nonisolated public var sDate: TimeInterval
    @NSManaged nonisolated public var sBinary: Data?
    @NSManaged nonisolated public var sUUID: UUID?
    @NSManaged nonisolated public var sURI: URL?
    @NSManaged nonisolated public var sTransformable: NSObject?
    @NSManaged nonisolated public var need: String?
    @NSManaged nonisolated public var tr2: [String]?
    @NSManaged nonisolated public var many: NSSet?
    @NSManaged nonisolated public var ord: NSOrderedSet?
    @NSManaged nonisolated public var one: GenB?

}

// MARK: Generated accessors for many
extension Alpha {

    @objc(addManyObject:)
    @NSManaged nonisolated public func addToMany(_ value: GenB)

    @objc(removeManyObject:)
    @NSManaged nonisolated public func removeFromMany(_ value: GenB)

    @objc(addMany:)
    @NSManaged nonisolated public func addToMany(_ values: NSSet)

    @objc(removeMany:)
    @NSManaged nonisolated public func removeFromMany(_ values: NSSet)

}

// MARK: Generated accessors for ord
extension Alpha {

    @objc(insertObject:inOrdAtIndex:)
    @NSManaged nonisolated public func insertIntoOrd(_ value: GenB, at idx: Int)

    @objc(removeObjectFromOrdAtIndex:)
    @NSManaged nonisolated public func removeFromOrd(at idx: Int)

    @objc(insertOrd:atIndexes:)
    @NSManaged nonisolated public func insertIntoOrd(_ values: [GenB], at indexes: NSIndexSet)

    @objc(removeOrdAtIndexes:)
    @NSManaged nonisolated public func removeFromOrd(at indexes: NSIndexSet)

    @objc(replaceObjectInOrdAtIndex:withObject:)
    @NSManaged nonisolated public func replaceOrd(at idx: Int, with value: GenB)

    @objc(replaceOrdAtIndexes:withOrd:)
    @NSManaged nonisolated public func replaceOrd(at indexes: NSIndexSet, with values: [GenB])

    @objc(addOrdObject:)
    @NSManaged nonisolated public func addToOrd(_ value: GenB)

    @objc(removeOrdObject:)
    @NSManaged nonisolated public func removeFromOrd(_ value: GenB)

    @objc(addOrd:)
    @NSManaged nonisolated public func addToOrd(_ values: NSOrderedSet)

    @objc(removeOrd:)
    @NSManaged nonisolated public func removeFromOrd(_ values: NSOrderedSet)

}

extension Alpha : Identifiable {

}
