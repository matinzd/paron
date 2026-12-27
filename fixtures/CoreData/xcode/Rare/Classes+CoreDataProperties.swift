//
//  Classes+CoreDataProperties.swift
//
//
//  This file was automatically generated and should not be edited.
//

public import Foundation
public import CoreData
import Shapes

public typealias ClassesCoreDataPropertiesSet = NSSet

extension Classes {

    @nonobjc public class func fetchRequest() -> NSFetchRequest<Classes> {
        return NSFetchRequest<Classes>(entityName: "Classes")
    }

    @NSManaged nonisolated public var own: Shape?
    @NSManaged nonisolated public var other: Shape?
    @NSManaged nonisolated public var none: Data?
    @NSManaged nonisolated public var text: String?
    @NSManaged nonisolated public var nothing: NSObject?

}

extension Classes : Identifiable {

}
