//
//  GenKid+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias GenKidCoreDataPropertiesSet = NSSet

extension GenKid {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<GenKid> {
        return NSFetchRequest<GenKid>(entityName: "GenKid")
    }

    @NSManaged nonisolated public var k: String?

}
