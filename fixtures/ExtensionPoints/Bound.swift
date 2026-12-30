import ExtensionFoundation

struct Reads: AppExtensionPoint.Capability {
    var id: String { "reads" }
}

enum Wide {
    struct Writes: AppExtensionPoint.Capability {
        var id: String
        init(_ kind: String) { id = kind }
    }
}

struct Sends<Value>: AppExtensionPoint.Capability {
    var id: String { "sends" }

    struct Later: AppExtensionPoint.Capability {
        var id: String { "later" }
    }
}

@main
struct Editor: AppExtension {
    var configuration: some AppExtensionConfiguration { ConnectionHandler { _ in true } }

    @Bind var extensionPoint: AppExtensionPoint {
        Identifier(host: "com.example.host", name: "editor")
        Implementing {
            Reads()
            Wide.Writes("all")
            Reads()
            Sends<Int>()
            Sends<[Int]>.Later()
        }
    }
}
