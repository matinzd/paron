import Foundation
import Shapes

/// Swift that finds a text in the framework, and uses another framework.
public func greeting(for name: String) -> String {
    let bundle = Bundle(for: Greeter.self)
    let format = NSLocalizedString("hello", bundle: bundle, comment: "")
    return String(format: format, name)
}

@objc public final class Greeter: NSObject {
    @objc public let name: String

    @objc public init(name: String) {
        self.name = name
    }

    /// Uses the Objective-C of the same framework and the one of `Shapes`.
    public var text: String {
        "\(Polite.goodbye(name)), \(Square(side: 2).area)"
    }
}
