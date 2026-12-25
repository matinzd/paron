import Base
import CDouble
import Foundation

/// The text comes from the resources of this package, and the name from another package.
public func greeting() -> String {
    #if IN_KIT
    String(format: NSLocalizedString("greeting", bundle: .module, comment: ""), baseName)
    #else
    "the setting IN_KIT is lost"
    #endif
}

public func double(_ number: Int32) -> Int32 {
    times_two(number)
}
