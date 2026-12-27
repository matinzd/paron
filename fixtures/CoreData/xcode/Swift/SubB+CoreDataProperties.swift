//
//  SubB+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias SubBCoreDataPropertiesSet = NSSet

extension SubB {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<SubB> {
        return NSFetchRequest<SubB>(entityName: "Gen2Sub")
    }

    @NSManaged nonisolated public var s: String?

}
