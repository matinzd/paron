//
//  Thing2+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias Thing2CoreDataPropertiesSet = NSSet

extension Thing2 {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<Thing2> {
        return NSFetchRequest<Thing2>(entityName: "Gen2M2")
    }

    @NSManaged nonisolated public var x: String?

}

extension Thing2 : Identifiable {

}
