import ExtensionFoundation
import ExtensionKit

let isShown = false

extension AppExtensionPoint {
    @Definition static var plain: AppExtensionPoint { Name("plain") }
    @Definition static var shown: AppExtensionPoint {
        Name("shown")
        UserInterface()
    }
    @Definition static var hidden: AppExtensionPoint {
        Name("hidden")
        UserInterface(false)
    }
    // The compiler does not write the value.
    @Definition static var constant: AppExtensionPoint {
        Name("constant")
        UserInterface(isShown)
    }
    @Definition static var secure: AppExtensionPoint {
        Name("secure")
        UserInterface(false)
        EnhancedSecurity(true)
        Scope(restriction: .application)
    }
    @Definition static var open: AppExtensionPoint {
        Name("open")
        EnhancedSecurity(false)
    }
    @Definition static var twice: AppExtensionPoint {
        Name("twice")
        UserInterface(true)
        UserInterface(false)
    }
    @Definition static var both: AppExtensionPoint {
        Name("both")
        Scope(restriction: .application)
        Scope(restriction: .application)
        UserInterface(true)
        EnhancedSecurity(false)
    }
    @Definition static var same: AppExtensionPoint {
        Name("plain")
        UserInterface()
    }
    @Definition static var spaces: AppExtensionPoint { Name("a name & é") }
}

struct Others: ExtensionPointDefining {
    @AppExtensionPoint.Definition var other: AppExtensionPoint { AppExtensionPoint.Name("other") }
}

struct Ignored {
    @AppExtensionPoint.Definition var it: AppExtensionPoint { AppExtensionPoint.Name("ignored") }
}
