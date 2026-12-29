import SwiftUI
import Tools

@main
struct MacrosApp: App {
    var body: some Scene {
        WindowGroup {
            VStack(spacing: 12) {
                Text("app: \(#madeByMacro)")
                Text("package: \(inPackage)")
            }
        }
    }
}
