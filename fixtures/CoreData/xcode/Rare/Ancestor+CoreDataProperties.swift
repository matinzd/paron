//
//  Ancestor+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias AncestorCoreDataPropertiesSet = NSSet

extension Ancestor {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<Ancestor> {
        return NSFetchRequest<Ancestor>(entityName: "Ancestor")
    }

    @NSManaged nonisolated public var one: Destination?
    @NSManaged nonisolated public var two: Destination?

}

extension Ancestor : Identifiable {

}
