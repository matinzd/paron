//
//  Child+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias ChildCoreDataPropertiesSet = NSSet

extension Child {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<Child> {
        return NSFetchRequest<Child>(entityName: "Child")
    }

    @NSManaged nonisolated public var own: String?

}
