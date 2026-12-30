import ExtensionFoundation
import SwiftUI

extension AppExtensionPoint {
    /// What another app can add to this one.
    @Definition static var editor: AppExtensionPoint {
        Name("editor")
        UserInterface()
    }
}

@main
struct HelloExtensionKit: App {
    var body: some Scene {
        WindowGroup {
            Editors()
        }
    }
}

struct Editors: View {
    @State private var monitor: AppExtensionPoint.Monitor?

    var body: some View {
        List(monitor?.identities ?? []) { editor in
            Text(editor.localizedName)
        }
        .task {
            monitor = try? await AppExtensionPoint.Monitor(appExtensionPoint: .editor)
        }
    }
}
