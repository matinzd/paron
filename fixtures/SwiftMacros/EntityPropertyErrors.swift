// Each of these is wrong on purpose.
import AppIntents

struct Film {
    let id: String

    @ComputedProperty var stored: String = ""
    @ComputedProperty var bare: String?
    @ComputedProperty let constant: String
    @ComputedProperty var untyped = ""
    @ComputedProperty var (first, second): (String, String)
    @ComputedProperty var observed: String { didSet {} }
    @ComputedProperty func function() {}
    @ComputedProperty var slow: String { get async { "" } }
    @ComputedProperty(title: "Both") var both: String { get async throws { "" } }
    @ComputedProperty var failing: String { get throws { "" } }

    @DeferredProperty var laterStored: String = ""
    @DeferredProperty let laterConstant: String
    @DeferredProperty var laterUntyped = ""
    @DeferredProperty func laterFunction() {}
    @DeferredProperty var quick: String { "" }
    @DeferredProperty var alsoQuick: String { get { "" } }
    @DeferredProperty var laterFailing: String { get throws { "" } }

    @available(iOS 27, *) @ComputedProperty var new: String { "" }
    @available(*, deprecated) @DeferredProperty var old: String { "" }
    @available(iOS 27, *) @ComputedProperty let newConstant: String
}

@ComputedProperty var global: String { "" }

enum Kind {
    @ComputedProperty var name: String { "" }
}

extension Film {
    @available(iOS 27, *) @ComputedProperty var newExtra: String { "" }
    @ComputedProperty var extra: String { "" }
}
