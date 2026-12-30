import ExtensionFoundation
import ExtensionKit

typealias Point = AppExtensionPoint

let name: StaticString = "name"

struct NotInTheCode: ExtensionPointDefining {
    @Point.Definition var it: Point { Point.Name(name) }
}

struct NoScope: ExtensionPointDefining {
    @Point.Definition var it: Point {
        Point.Name("scope")
        Point.Scope()
    }
}

struct Shown: ExtensionPointDefining {
    @Point.Definition var it: Point {
        Point.Name("shown")
        Point.UserInterface()
        Point.EnhancedSecurity()
    }
}

struct Secure: ExtensionPointDefining {
    @Point.Definition var it: Point {
        Point.Name("secure")
        Point.EnhancedSecurity(true)
        Point.UserInterface(true)
    }
}

struct Mine: Point.Attribute {}

struct Unknown: ExtensionPointDefining {
    @Point.Definition var it: Point {
        Point.Name("mine")
        Mine()
    }
}

let shown = Point.UserInterface()

struct Constant: ExtensionPointDefining {
    @Point.Definition var it: Point {
        Point.Name("constant")
        shown
    }
}
