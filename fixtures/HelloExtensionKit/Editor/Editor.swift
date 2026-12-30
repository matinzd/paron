import ExtensionFoundation
import ExtensionKit
import SwiftUI

@main
struct Editor: AppExtension {
    @AppExtensionPoint.Bind
    static var boundExtensionPoint: AppExtensionPoint {
        AppExtensionPoint.Identifier(host: "com.example.hello-extensionkit", name: "editor")
    }

    var configuration: AppExtensionSceneConfiguration {
        AppExtensionSceneConfiguration(EditorScene())
    }
}

struct EditorScene: AppExtensionScene {
    var body: some AppExtensionScene {
        PrimitiveAppExtensionScene(id: "editor") {
            Text("Hello from the extension")
        } onConnection: { _ in
            true
        }
    }
}
