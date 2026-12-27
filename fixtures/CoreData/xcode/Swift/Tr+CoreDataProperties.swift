//
//  Tr+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias TrCoreDataPropertiesSet = NSSet

extension Tr {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<Tr> {
        return NSFetchRequest<Tr>(entityName: "Gen2Trans")
    }

    @NSManaged nonisolated public var v: String?

}

extension Tr : Identifiable {

}
