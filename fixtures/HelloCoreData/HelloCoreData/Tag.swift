import CoreData

/// Xcode writes only the properties of this class.
@objc(Tag)
public class Tag: NSManagedObject {
    var title: String { "#" + (name ?? "") }
}
