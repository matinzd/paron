//
//  GenB+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias GenBCoreDataPropertiesSet = NSSet

extension GenB {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<GenB> {
        return NSFetchRequest<GenB>(entityName: "GenB")
    }

    @NSManaged nonisolated public var a: Alpha?
    @NSManaged nonisolated public var a2: Alpha?
    @NSManaged nonisolated public var a3: Alpha?

}

extension GenB : Identifiable {

}
