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

@main
struct Editor: AppExtension {
    var configuration: some AppExtensionConfiguration { ConnectionHandler { _ in true } }

    @Bind var extensionPoint: AppExtensionPoint {
        Identifier(host: "com.example.host", name: "editor")
        Implementing {
            Reads()
            Wide.Writes("all")
            Reads()
        }
    }
}
