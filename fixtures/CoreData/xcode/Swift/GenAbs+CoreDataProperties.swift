//
//  GenAbs+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias GenAbsCoreDataPropertiesSet = NSSet

extension GenAbs {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<GenAbs> {
        return NSFetchRequest<GenAbs>(entityName: "GenAbs")
    }

    @NSManaged nonisolated public var id: UUID?

}

extension GenAbs : Identifiable {

}
