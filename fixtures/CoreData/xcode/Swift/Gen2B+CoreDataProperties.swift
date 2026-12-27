//
//  Gen2B+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData


public typealias Gen2BCoreDataPropertiesSet = NSSet

extension Gen2B {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<Gen2B> {
        return NSFetchRequest<Gen2B>(entityName: "Gen2B")
    }

    @NSManaged nonisolated public var a: Gen2A?

}

extension Gen2B : Identifiable {

}
