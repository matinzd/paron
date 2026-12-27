//
//  Gen2A+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias Gen2ACoreDataPropertiesSet = NSSet

extension Gen2A {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<Gen2A> {
        return NSFetchRequest<Gen2A>(entityName: "Gen2A")
    }

    @NSManaged nonisolated public var id: UUID?
    @NSManaged nonisolated public var opt: NSNumber?
    @NSManaged nonisolated public var reqI: NSNumber?
    @NSManaged nonisolated public var reqD: Date?
    @NSManaged nonisolated public var b: NSNumber?
    @NSManaged nonisolated public var dbl: NSNumber?
    @NSManaged nonisolated public var fl: NSNumber?
    @NSManaged nonisolated public var i32: NSNumber?
    @NSManaged nonisolated public var Cap: String?
    @NSManaged nonisolated public var data: Data?
    @NSManaged nonisolated public var tt: Foo?
    @NSManaged nonisolated public var u_x: String?
    @NSManaged nonisolated public var kids: NSSet?
    @NSManaged nonisolated public var nc: NSManagedObject?
    @NSManaged nonisolated public var ncs: NSSet?

}

// MARK: Generated accessors for kids
extension Gen2A {

    @objc(addKidsObject:)
    @NSManaged nonisolated public func addToKids(_ value: Gen2B)

    @objc(removeKidsObject:)
    @NSManaged nonisolated public func removeFromKids(_ value: Gen2B)

    @objc(addKids:)
    @NSManaged nonisolated public func addToKids(_ values: NSSet)

    @objc(removeKids:)
    @NSManaged nonisolated public func removeFromKids(_ values: NSSet)

}

// MARK: Generated accessors for ncs
extension Gen2A {

    @objc(addNcsObject:)
    @NSManaged nonisolated public func addToNcs(_ value: NSManagedObject)

    @objc(removeNcsObject:)
    @NSManaged nonisolated public func removeFromNcs(_ value: NSManagedObject)

    @objc(addNcs:)
    @NSManaged nonisolated public func addToNcs(_ values: NSSet)

    @objc(removeNcs:)
    @NSManaged nonisolated public func removeFromNcs(_ values: NSSet)

}

extension Gen2A : Identifiable {

}
