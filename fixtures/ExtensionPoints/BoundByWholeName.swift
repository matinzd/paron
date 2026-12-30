import ExtensionFoundation

@main
struct Editor: AppExtension {
    var configuration: some AppExtensionConfiguration { ConnectionHandler { _ in true } }
}

extension Editor {
    // Any name will do.
    @AppExtensionPoint.Bind static var it: AppExtensionPoint {
        AppExtensionPoint.Identifier("com.example.\"é\" & <editor>")
    }
}

// This is no extension.
struct Other: ExtensionPointDefining {
    @AppExtensionPoint.Bind static var it: AppExtensionPoint {
        AppExtensionPoint.Identifier("com.example.other")
    }
}
