import ExtensionFoundation

let host: StaticString = "com.example.host"
let reads = AppExtensionPoint.Capabilities { Reads() }

struct Reads: AppExtensionPoint.Capability {
    var id: String { "reads" }
}

protocol Plain: AppExtension {}

extension Plain {
    var configuration: some AppExtensionConfiguration { ConnectionHandler { _ in true } }
}

struct NotInTheCode: Plain {
    @Bind var extensionPoint: AppExtensionPoint { Identifier(host: host, name: "editor") }
}

struct NoCapability: Plain {
    @Bind var extensionPoint: AppExtensionPoint {
        Identifier("com.example.host.editor")
        Implementing {}
    }
}

struct AConstant: Plain {
    @Bind var extensionPoint: AppExtensionPoint {
        Identifier("com.example.host.editor")
        reads
    }
}

struct One: Plain {
    @Bind var extensionPoint: AppExtensionPoint { Identifier("com.example.host.one") }
    @Bind var second: AppExtensionPoint { Identifier("com.example.host.two") }
}

struct Wrong: Plain {
    @Bind var extensionPoint: AppExtensionPoint { Identifier(host) }
}
