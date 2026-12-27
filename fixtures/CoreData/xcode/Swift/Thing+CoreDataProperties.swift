//
//  Thing+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias ThingCoreDataPropertiesSet = NSSet

extension Thing {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<Thing> {
        return NSFetchRequest<Thing>(entityName: "Gen2M")
    }

    @NSManaged nonisolated public var x: String?

}

extension Thing : Identifiable {

}
